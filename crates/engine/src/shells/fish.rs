use std::io;
use std::path::Path;

use portable_pty::CommandBuilder;

use super::adapter::{ShellAdapter, ShellCommand, ShellSetup};
use super::environment::{shell_command, write_secret};
use super::names::quoted_for_fish;

const HOOKS_FILE: &str = "hooks.fish";
const MESSAGES_OF_THE_HOOKS: [&str; 3] = ["first-prompt", "command", "command-ended"];

pub struct OwnFish {
    setup: ShellSetup,
}

impl OwnFish {
    pub const fn new(setup: ShellSetup) -> Self {
        Self { setup }
    }

    fn start_of_hooks(&self) -> String {
        let folder = quoted_for_fish(&self.setup.messages.to_string_lossy());
        let hooks = self.setup.scripts.join(HOOKS_FILE);
        let hooks = quoted_for_fish(&hooks.to_string_lossy());
        format!("set --global omegaterm_folder {folder}; source {hooks}")
    }
}

impl ShellAdapter for OwnFish {
    fn launch(&mut self) -> io::Result<CommandBuilder> {
        write_secret(&self.setup)?;
        let mut command = shell_command(&self.setup);
        command.args(["--login", "-i", "--init-command"]);
        command.arg(self.start_of_hooks());
        Ok(command)
    }

    fn submit(&mut self, command: &ShellCommand) -> io::Result<Vec<u8>> {
        Ok(command.typed_as_a_line())
    }

    fn change_folder(&self, folder: &Path) -> String {
        format!("cd {}", quoted_for_fish(&folder.to_string_lossy()))
    }

    fn reports_first_prompt(&self) -> bool {
        true
    }

    fn may_send(&self, kind: &str) -> bool {
        MESSAGES_OF_THE_HOOKS.contains(&kind)
    }
}
