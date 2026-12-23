use std::io;
use std::path::Path;

use portable_pty::CommandBuilder;

use super::adapter::{CommandPainter, EchoEnd, ShellAdapter, ShellCommand, ShellSetup};
use super::environment::{give_secret_in_file, shell_command};
use super::names::quoted_for_posix;
use super::remote::start::give_ssh_function;

const HOOKS_FILE: &str = "hooks.bash";
const CLEAR_LINE: char = '\x15';
const TAKE_NEXT_AS_TEXT: char = '\x16';
const ENTER: char = '\r';
const ESCAPE_KEY_OF_SSH: char = '~';
const SILENCE_VARIABLE: &str = "BASH_SILENCE_DEPRECATION_WARNING";
const SILENCED_BY_OMEGATERM_VARIABLE: &str = "OMEGATERM_SILENCES_BASH";
const YES: &str = "1";

pub struct Bash {
    setup: ShellSetup,
}

impl Bash {
    pub const fn new(setup: ShellSetup) -> Self {
        Self { setup }
    }
}

pub fn typed_into_bash(command: &str) -> Vec<u8> {
    let mut typed = String::from(CLEAR_LINE);
    for character in command.chars() {
        let has_a_meaning = character.is_control() || character == ESCAPE_KEY_OF_SSH;
        typed.extend(has_a_meaning.then_some(TAKE_NEXT_AS_TEXT));
        typed.push(character);
    }
    typed.push(ENTER);
    typed.into_bytes()
}

impl ShellAdapter for Bash {
    fn launch(&mut self) -> io::Result<CommandBuilder> {
        let mut command = shell_command(&self.setup);
        command.arg("--rcfile");
        command.arg(self.setup.scripts.join(HOOKS_FILE));
        command.arg("-i");
        give_secret_in_file(&mut command, &self.setup)?;
        give_ssh_function(&self.setup)?;
        if command.get_env(SILENCE_VARIABLE).is_none() {
            command.env(SILENCE_VARIABLE, YES);
            command.env(SILENCED_BY_OMEGATERM_VARIABLE, YES);
        }
        Ok(command)
    }

    fn submit(&mut self, command: &ShellCommand) -> io::Result<Vec<u8>> {
        Ok(typed_into_bash(&command.text))
    }

    fn change_folder(&self, folder: &Path) -> String {
        format!("cd -- {}", quoted_for_posix(&folder.to_string_lossy()))
    }

    fn echo_end(&self) -> EchoEnd {
        EchoEnd::AtFirstLineBreak
    }

    fn painter(&self) -> CommandPainter {
        CommandPainter::Engine
    }
}
