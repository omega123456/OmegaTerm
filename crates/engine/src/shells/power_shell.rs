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
use super::module_commands::ModuleSearch;
use super::remote::connection::AfterConnection;
use super::remote::start::give_start_of_ssh;
use super::windows_names::WindowsNames;
use crate::command_line::completions::{FoundCompletions, MOST_COMPLETIONS};
use crate::contract::snapshot::Completion;

const HOOKS_FILE: &str = "host.ps1";
const SSH_FILE: &str = "ssh.ps1";
const PLACE_FOR_SSH: &str = "FUNCTIONS_FOR_SSH";
const PIPE_VARIABLE: &str = "OMEGATERM_PIPE";
const SINGLE_QUOTES: [char; 5] = ['\'', '‘', '’', '‚', '‛'];
const LONGEST_MODULE_LISTING: Duration = Duration::from_mins(1);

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
    AfterSsh {
        connects_again: bool,
        line: Option<String>,
    },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LinkMessage {
    Unfinished,
    Names(WindowsNames),
    Completions(PowerShellCompletions),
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

pub fn hooks_of_power_shell(scripts: &Path) -> io::Result<String> {
    let functions_for_ssh = fs::read_to_string(scripts.join(SSH_FILE))?;
    let hooks = fs::read_to_string(scripts.join(HOOKS_FILE))?;
    Ok(hooks.replace(PLACE_FOR_SSH, &functions_for_ssh))
}

impl ShellAdapter for PowerShell {
    fn launch(&mut self) -> io::Result<CommandBuilder> {
        let hooks = hooks_of_power_shell(&self.setup.scripts)?;
        give_start_of_ssh(&self.setup)?;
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

    fn ask_for_completions(&mut self, question: CompletionQuestion<'_>) -> Option<Vec<u8>> {
        let request = LinkRequest::Complete {
            number: question.number,
            text: question.text.into(),
            cursor: position_in_units(question.text, question.cursor),
        };
        if let Err(error) = self.send(&request) {
            log::warn!("PowerShell could not be asked for completions: {error}");
        }
        None
    }

    fn go_on_after_connection(&mut self, after: &AfterConnection) -> Vec<u8> {
        if after.ended.status.is_success() {
            return Vec::new();
        }
        let request = LinkRequest::AfterSsh {
            connects_again: after.connects_again,
            line: after.line.clone(),
        };
        if let Err(error) = self.send(&request) {
            log::warn!("PowerShell could not be told how to go on after ssh: {error}");
        }
        Vec::new()
    }

    fn module_search(&self, module_path: &str) -> Option<ModuleSearch> {
        Some(ModuleSearch {
            power_shell: self.setup.shell.program.clone(),
            home: self.setup.home.clone(),
            module_path: module_path.into(),
            patience: LONGEST_MODULE_LISTING,
        })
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
