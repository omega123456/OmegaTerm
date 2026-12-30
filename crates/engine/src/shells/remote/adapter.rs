use std::io;
use std::path::{Path, PathBuf};

use portable_pty::CommandBuilder;

use super::linux_folder::linux_folder;
use super::questions::Question;
use super::simple_shell::SimpleShell;
use super::start::{LoginShell, start_command};
use crate::command_line::completions::remote_files::start_of_path;
use crate::shells::adapter::{
    CommandPainter, CompletionQuestion, CompletionSource, EchoEnd, ShellAdapter, ShellCommand,
    ShellSetup,
};
use crate::shells::bash::typed_into_bash;
use crate::shells::environment::shell_command;
use crate::shells::names::quoted_for_posix;

const ENTER: u8 = b'\r';
const ESCAPE_KEY_OF_SSH: char = '~';
const LINUX_HOME: &str = "~";

pub struct StartingDistribution {
    setup: ShellSetup,
    distribution: String,
}

impl StartingDistribution {
    pub const fn new(setup: ShellSetup, distribution: String) -> Self {
        Self {
            setup,
            distribution,
        }
    }

    fn folder_for_windows(&self) -> &Path {
        if linux_folder(&self.setup.folder).is_some() {
            return Path::new(LINUX_HOME);
        }
        &self.setup.folder
    }
}

impl ShellAdapter for StartingDistribution {
    fn launch(&mut self) -> io::Result<CommandBuilder> {
        let mut command = shell_command(&self.setup);
        command.cwd(&self.setup.home);
        command.args(["--distribution", &self.distribution, "--cd"]);
        command.arg(self.folder_for_windows());
        command.args(["--exec", "sh", "-c"]);
        command.arg(start_command(&self.setup.scripts, &self.setup.secret)?);
        Ok(command)
    }

    fn submit(&mut self, _command: &ShellCommand) -> io::Result<Vec<u8>> {
        Err(not_possible("a shell that is starting takes no commands"))
    }

    fn change_folder(&self, folder: &Path) -> String {
        change_folder(folder)
    }

    fn completions(&self) -> CompletionSource {
        CompletionSource::Elsewhere
    }
}

pub fn adapter_elsewhere(login_shell: LoginShell, home: PathBuf) -> Box<dyn ShellAdapter> {
    if login_shell == LoginShell::BusyBox {
        return Box::new(SimpleShell::busybox(home));
    }
    if login_shell == LoginShell::Sh {
        return Box::new(SimpleShell::new(home));
    }
    Box::new(RemoteShell::new(login_shell, home))
}

pub struct RemoteShell {
    login_shell: LoginShell,
    home: PathBuf,
}

impl RemoteShell {
    pub const fn new(login_shell: LoginShell, home: PathBuf) -> Self {
        Self { login_shell, home }
    }
}

impl ShellAdapter for RemoteShell {
    fn launch(&mut self) -> io::Result<CommandBuilder> {
        Err(started_by_its_script())
    }

    fn exchanges_encoded_commands(&self) -> bool {
        matches!(self.login_shell, LoginShell::Bash | LoginShell::Zsh)
    }

    fn submit(&mut self, command: &ShellCommand) -> io::Result<Vec<u8>> {
        if !self.exchanges_encoded_commands() {
            return Ok(typed_into_bash(&command.text, &[ESCAPE_KEY_OF_SSH]));
        }
        let mut typed = Question::RunCommand(command.text.clone()).typed();
        if self.login_shell == LoginShell::Bash {
            typed.push(ENTER);
        }
        Ok(typed)
    }

    fn change_folder(&self, folder: &Path) -> String {
        change_folder(folder)
    }

    fn echo_end(&self) -> EchoEnd {
        if self.login_shell == LoginShell::Zsh {
            return EchoEnd::AtEnteredMessage;
        }
        EchoEnd::AtFirstLineBreak
    }

    fn painter(&self) -> CommandPainter {
        CommandPainter::Engine
    }

    fn completions(&self) -> CompletionSource {
        CompletionSource::Elsewhere
    }

    fn ask_for_completions(&mut self, question: CompletionQuestion<'_>) -> Option<Vec<u8>> {
        self.ask(&question_about_files(question, &self.home))
    }

    fn ask(&self, question: &Question) -> Option<Vec<u8>> {
        Some(question.typed())
    }
}

pub(super) fn question_about_files(question: CompletionQuestion<'_>, home: &Path) -> Question {
    let before_cursor: String = question.text.chars().take(question.cursor).collect();
    Question::ListFiles {
        number: question.number,
        start_of_path: start_of_path(&before_cursor, home),
    }
}

pub(super) fn started_by_its_script() -> io::Error {
    not_possible("a shell elsewhere is started by its script")
}

pub(super) fn change_folder(folder: &Path) -> String {
    let slashed = folder.to_string_lossy().replace('\\', "/");
    format!("cd -- {}", quoted_for_posix(&slashed))
}

fn not_possible(reason: &str) -> io::Error {
    io::Error::new(io::ErrorKind::Unsupported, reason)
}
