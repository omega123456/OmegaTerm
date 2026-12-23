use std::io;
use std::path::Path;

use portable_pty::CommandBuilder;

use super::adapter::{ShellAdapter, ShellCommand, ShellSetup};
use super::environment::shell_command;
use super::names::quoted_for_posix;
use crate::contract::shells::ShellId;

pub struct PlainShell {
    setup: ShellSetup,
}

impl PlainShell {
    pub const fn new(setup: ShellSetup) -> Self {
        Self { setup }
    }
}

impl ShellAdapter for PlainShell {
    fn launch(&mut self) -> io::Result<CommandBuilder> {
        let mut command = shell_command(&self.setup);
        match &self.setup.shell.id {
            ShellId::Wsl(distribution) => {
                command.cwd(&self.setup.home);
                command.args(["--distribution", distribution, "--cd"]);
                command.arg(&self.setup.folder);
            }
            _ => command.args(["--login", "-i"]),
        }
        Ok(command)
    }

    fn submit(&mut self, command: &ShellCommand) -> io::Result<Vec<u8>> {
        Ok(format!("{}\r", command.text).into_bytes())
    }

    fn change_folder(&self, folder: &Path) -> String {
        format!("cd {}", quoted_for_posix(&folder.to_string_lossy()))
    }
}
