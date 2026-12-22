use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use crossbeam_channel::{Sender, unbounded};
use portable_pty::CommandBuilder;
use serde::{Deserialize, Serialize};

use super::adapter::{
    CommandPainter, CompletionQuestion, CompletionSource, LinkReceiver, ShellAdapter, ShellCommand,
    ShellSetup, TIME_FOR_A_WINDOWS_SHELL_TO_BEGIN,
};
use super::environment::{give_secret, shell_command};
use super::names::ShellNames;
use super::posix_paths::posix_path;
use crate::command_line::completions::{FoundCompletions, MOST_COMPLETIONS};
use crate::contract::snapshot::Completion;

const HOOKS_FILE: &str = "host.ps1";
const PIPE_VARIABLE: &str = "OMEGATERM_PIPE";
const PATH_VARIABLE: &str = "PATH";
const WINDOWS_PATH_SEPARATOR: char = ';';
const SINGLE_QUOTES: [char; 5] = ['\'', '‘', '’', '‚', '‛'];
const FISH_PATH_SEPARATOR: &str = ":";

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LinkRequest {
    Run {
        text: String,
        painted: String,
    },
    Complete {
        number: u64,
        text: String,
        cursor: usize,
    },
    Clear,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LinkMessage {
    Unfinished,
    Names(PowerShellNames),
    Completions(PowerShellCompletions),
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq)]
pub struct PowerShellNames {
    pub commands: Vec<String>,
    pub variables: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq)]
pub struct PowerShellCompletions {
    pub number: u64,
    pub start: usize,
    pub length: usize,
    pub items: Vec<PowerShellCompletion>,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq)]
pub struct PowerShellCompletion {
    pub text: String,
    pub tip: Option<String>,
}

impl PowerShellNames {
    pub fn into_shell_names(self) -> ShellNames {
        let mut names = ShellNames::default();
        for command in &self.commands {
            names.add_command(command);
        }
        for (name, value) in &self.variables {
            add_windows_variable(&mut names, name, value);
        }
        names
    }
}

impl PowerShellCompletions {
    pub fn into_found(self, text: &str) -> FoundCompletions {
        let start = characters_before(text, self.start);
        let end = characters_before(text, self.start + self.length);
        FoundCompletions {
            start,
            length: end - start,
            items: self
                .items
                .into_iter()
                .take(MOST_COMPLETIONS)
                .map(PowerShellCompletion::into_completion)
                .collect(),
        }
    }
}

impl PowerShellCompletion {
    fn into_completion(self) -> Completion {
        let description = self.tip.filter(|tip| !tip.is_empty() && *tip != self.text);
        Completion {
            text: self.text,
            description,
        }
    }
}

fn quoted_for_power_shell(text: &str) -> String {
    let mut quoted = String::from("'");
    for character in text.chars() {
        quoted.push(character);
        quoted.extend(SINGLE_QUOTES.contains(&character).then_some(character));
    }
    quoted.push('\'');
    quoted
}

fn characters_before(text: &str, position: usize) -> usize {
    let mut units = 0;
    text.chars()
        .take_while(|character| {
            units += character.len_utf16();
            units <= position
        })
        .count()
}

fn position_in_units(text: &str, characters: usize) -> usize {
    text.chars().take(characters).map(char::len_utf16).sum()
}

pub fn add_windows_variable(names: &mut ShellNames, name: &str, value: &str) {
    if name.eq_ignore_ascii_case(PATH_VARIABLE) {
        names.add_variable(PATH_VARIABLE, &path_list_for_fish(value));
        return;
    }
    names.add_variable(name, value);
}

fn path_list_for_fish(folders: &str) -> String {
    folders
        .split(WINDOWS_PATH_SEPARATOR)
        .filter(|folder| !folder.is_empty())
        .map(|folder| posix_path(Path::new(folder)))
        .collect::<Vec<_>>()
        .join(FISH_PATH_SEPARATOR)
}

pub struct PowerShell {
    setup: ShellSetup,
    link: Option<Sender<String>>,
}

impl PowerShell {
    pub const fn new(setup: ShellSetup) -> Self {
        Self { setup, link: None }
    }

    pub fn use_link(&mut self, link: Sender<String>) {
        self.link = Some(link);
    }

    fn send(&self, request: &LinkRequest) -> io::Result<()> {
        let line = serde_json::to_string(request)?;
        let link = self.link.as_ref().ok_or(io::ErrorKind::NotConnected)?;
        link.send(line)
            .map_err(|_| io::ErrorKind::BrokenPipe.into())
    }
}

pub fn receive_line(line: &str, receive: &LinkReceiver) {
    match serde_json::from_str(line) {
        Ok(message) => receive(message),
        Err(error) => log::warn!(
            "a message from PowerShell could not be read, at column {}",
            error.column()
        ),
    }
}

impl ShellAdapter for PowerShell {
    fn launch(&mut self) -> io::Result<CommandBuilder> {
        let hooks = fs::read_to_string(self.setup.scripts.join(HOOKS_FILE))?;
        let (link, requests) = unbounded();
        let pipe = open_link(requests, Arc::clone(&self.setup.receive_link))?;
        self.use_link(link);

        let mut command = shell_command(&self.setup);
        command.args(["-NoLogo", "-NoExit", "-Command"]);
        command.arg(hooks);
        give_secret(&mut command, &self.setup);
        command.env(PIPE_VARIABLE, pipe);
        Ok(command)
    }

    fn submit(&mut self, command: &ShellCommand) -> io::Result<Vec<u8>> {
        self.send(&LinkRequest::Run {
            text: command.text.clone(),
            painted: command.painted.clone(),
        })?;
        Ok(Vec::new())
    }

    fn change_folder(&self, folder: &Path) -> String {
        let folder = quoted_for_power_shell(&folder.to_string_lossy());
        format!("Set-Location -LiteralPath {folder}")
    }

    fn painter(&self) -> CommandPainter {
        CommandPainter::Shell
    }

    fn completions(&self) -> CompletionSource {
        CompletionSource::PowerShell
    }

    fn ask_for_completions(&mut self, question: CompletionQuestion<'_>) {
        let request = LinkRequest::Complete {
            number: question.number,
            text: question.text.into(),
            cursor: position_in_units(question.text, question.cursor),
        };
        if let Err(error) = self.send(&request) {
            log::warn!("PowerShell could not be asked for completions: {error}");
        }
    }

    fn time_until_control_c_works(&self) -> Duration {
        TIME_FOR_A_WINDOWS_SHELL_TO_BEGIN
    }

    fn clears_its_screen(&mut self) -> bool {
        self.send(&LinkRequest::Clear).is_ok()
    }
}

#[cfg(windows)]
fn open_link(
    requests: crossbeam_channel::Receiver<String>,
    receive: LinkReceiver,
) -> io::Result<String> {
    super::private_pipe::serve(requests, receive)
}

#[cfg(unix)]
fn open_link(
    _requests: crossbeam_channel::Receiver<String>,
    _receive: LinkReceiver,
) -> io::Result<String> {
    Err(io::ErrorKind::Unsupported.into())
}
