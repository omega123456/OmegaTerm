use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use portable_pty::CommandBuilder;

use super::bash::Bash;
use super::cmd::Cmd;
use super::fish::OwnFish;
use super::module_commands::ModuleSearch;
use super::plain::PlainShell;
use super::power_shell::{LinkMessage, PowerShell};
use super::remote::adapter::StartingDistribution;
use super::remote::connection::AfterConnection;
use super::remote::questions::{Question, answer_after_connection};
use super::zsh::Zsh;
use crate::contract::shells::{ShellDescription, ShellId};

pub type LinkReceiver = Arc<dyn Fn(LinkMessage) + Send + Sync>;

#[derive(Clone)]
pub struct ShellSetup {
    pub shell: ShellDescription,
    pub folder: PathBuf,
    pub home: PathBuf,
    pub messages: PathBuf,
    pub conversations: PathBuf,
    pub scripts: PathBuf,
    pub secret: String,
    pub receive_link: LinkReceiver,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ShellCommand {
    pub text: String,
    pub painted: String,
}

impl ShellCommand {
    pub fn typed_as_a_line(&self) -> Vec<u8> {
        format!("{}\r", self.text).into_bytes()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EchoEnd {
    NeverHidden,
    AtEnteredMessage,
    AtFirstLineBreak,
    AfterTypedLine,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CommandPainter {
    Engine,
    Shell,
    Nobody,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CompletionSource {
    Fish,
    PowerShell,
    Files,
    Elsewhere,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CompletionQuestion<'text> {
    pub number: u64,
    pub text: &'text str,
    pub cursor: usize,
}

pub const TIME_FOR_A_WINDOWS_SHELL_TO_BEGIN: Duration = Duration::from_millis(150);

pub trait ShellAdapter: Send {
    fn launch(&mut self) -> io::Result<CommandBuilder>;

    fn submit(&mut self, command: &ShellCommand) -> io::Result<Vec<u8>>;

    fn exchanges_encoded_commands(&self) -> bool {
        false
    }

    fn next_lines(&mut self) -> Option<Vec<u8>> {
        None
    }

    fn has_waiting_lines(&self) -> bool {
        false
    }

    fn forget_waiting_lines(&mut self) {}

    fn change_folder(&self, folder: &Path) -> String;

    fn may_send(&self, _kind: &str) -> bool {
        true
    }

    fn is_unfinished(&self, _text: &str) -> bool {
        false
    }

    fn echo_end(&self) -> EchoEnd {
        EchoEnd::NeverHidden
    }

    fn reports_running_commands(&self) -> bool {
        true
    }

    fn reports_first_prompt(&self) -> bool {
        false
    }

    fn painter(&self) -> CommandPainter {
        CommandPainter::Nobody
    }

    fn completions(&self) -> CompletionSource {
        CompletionSource::Fish
    }

    fn aliases(&self) -> Vec<String> {
        Vec::new()
    }

    fn ask_for_completions(&mut self, _question: CompletionQuestion<'_>) -> Option<Vec<u8>> {
        None
    }

    fn ask(&self, _question: &Question) -> Option<Vec<u8>> {
        None
    }

    fn go_on_after_connection(&mut self, after: &AfterConnection) -> Vec<u8> {
        answer_after_connection(after)
    }

    fn module_search(&self, _module_path: &str) -> Option<ModuleSearch> {
        None
    }

    fn time_until_control_c_works(&self) -> Duration {
        Duration::ZERO
    }

    fn clear_screen_command(&self) -> Option<&'static str> {
        None
    }

    fn clears_its_screen(&mut self) -> bool {
        false
    }

    fn shows_prompt_line(&self) -> bool {
        false
    }
}

pub fn adapter_for(setup: ShellSetup) -> Box<dyn ShellAdapter> {
    match setup.shell.id.clone() {
        ShellId::Zsh => Box::new(Zsh::new(setup)),
        ShellId::Bash => Box::new(Bash::new(setup)),
        ShellId::PowerShell | ShellId::PowerShell7 => Box::new(PowerShell::new(setup)),
        ShellId::Cmd => Box::new(Cmd::new(setup)),
        ShellId::Wsl(distribution) => Box::new(StartingDistribution::new(setup, distribution)),
        ShellId::Fish => Box::new(OwnFish::new(setup)),
        ShellId::GitBash => Box::new(PlainShell::new(setup)),
    }
}
