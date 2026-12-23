use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use portable_pty::CommandBuilder;

use super::adapter::{CommandPainter, EchoEnd, ShellAdapter, ShellCommand, ShellSetup};
use super::environment::{give_secret, shell_command};
use super::names::quoted_for_posix;
use super::remote::start::give_ssh_function;

const RUN_KEY: &[u8] = b"\x1b[92781~";
const COMMAND_FILE: &str = "command";
const START_FOLDER: &str = "zsh";
const HOOKS_FILE: &str = "hooks.zsh";
const START_FILES: [&str; 3] = ["zshenv", "zprofile", "zshrc"];
const START_FOLDER_VARIABLE: &str = "ZDOTDIR";
const PERSONAL_FOLDER_VARIABLE: &str = "OMEGATERM_USER_ZDOTDIR";

pub struct Zsh {
    setup: ShellSetup,
}

impl Zsh {
    pub const fn new(setup: ShellSetup) -> Self {
        Self { setup }
    }

    fn prepare_start_folder(&self) -> io::Result<PathBuf> {
        let folder = self.setup.messages.join(START_FOLDER);
        fs::create_dir_all(&folder)?;
        for file in START_FILES {
            fs::copy(
                self.setup.scripts.join(file),
                folder.join(format!(".{file}")),
            )?;
        }
        fs::copy(self.setup.scripts.join(HOOKS_FILE), folder.join(HOOKS_FILE))?;
        Ok(folder)
    }
}

impl ShellAdapter for Zsh {
    fn launch(&mut self) -> io::Result<CommandBuilder> {
        let mut command = shell_command(&self.setup);
        command.arg("-l");
        give_secret(&mut command, &self.setup);
        if let Some(personal_folder) = env::var_os(START_FOLDER_VARIABLE) {
            command.env(PERSONAL_FOLDER_VARIABLE, personal_folder);
        }
        command.env(START_FOLDER_VARIABLE, self.prepare_start_folder()?);
        give_ssh_function(&self.setup)?;
        Ok(command)
    }

    fn submit(&mut self, command: &ShellCommand) -> io::Result<Vec<u8>> {
        fs::write(self.setup.messages.join(COMMAND_FILE), &command.text)?;
        Ok(RUN_KEY.into())
    }

    fn change_folder(&self, folder: &Path) -> String {
        format!("cd -- {}", quoted_for_posix(&folder.to_string_lossy()))
    }

    fn echo_end(&self) -> EchoEnd {
        EchoEnd::AtEnteredMessage
    }

    fn painter(&self) -> CommandPainter {
        CommandPainter::Engine
    }
}
