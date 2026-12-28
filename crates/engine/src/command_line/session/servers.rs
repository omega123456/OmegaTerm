use std::path::{Path, PathBuf};

use super::PaneSession;
use super::connections::coloured_line;
use super::levels::ShellLocation;
use crate::agents::command_words::CommandSyntax;
use crate::contract::remote::{RepeatableLogin, ServerName, ServerSplit};
use crate::shells::remote::connection::AnnouncedShell;
use crate::shells::remote::repeating::TypedCommand;

const THIS_COMPUTER: &str = "this computer";
const ROOT_FOLDER: &str = "/";
const LEAVE_FULL_SCREEN: &str = "\x1b[?1049l";
const USUAL_KEYS_AND_MOUSE: &str =
    "\x1b[?1l\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1004l\x1b[?1006l";
const VISIBLE_CURSOR: &str = "\x1b[?25h";
const USUAL_COLOURS: &str = "\x1b[0m";

impl PaneSession {
    pub(super) fn line_after_a_lost_connection(&self) -> String {
        let line = coloured_line(&format!("Back on {}.", self.name_of_place()));
        if !self.shell.emulator.has_alternate_screen() {
            return line;
        }
        format!("{LEAVE_FULL_SCREEN}{USUAL_KEYS_AND_MOUSE}{VISIBLE_CURSOR}{USUAL_COLOURS}{line}")
    }

    pub(super) fn command_to_repeat(&self, announced: &AnnouncedShell) -> Option<String> {
        let login = announced.login.as_ref()?;
        let level = self.levels.current();
        if level.lies_above_another_shell() {
            return None;
        }
        let typed = level.stage.submitted_text().map(|text| TypedCommand {
            text,
            syntax: CommandSyntax::of(&self.setup.shell.id),
        });
        login.command_to_repeat(typed)
    }

    pub(super) fn server_split(&self) -> Option<ServerSplit> {
        let server = self.levels.shown().identity.location.server_name()?;
        if self.setup.options.choices.runs_ssh_plainly {
            return None;
        }
        let split = self
            .repeatable_login(server)
            .map_or(ServerSplit::NotRepeatable, ServerSplit::Repeats);
        Some(split)
    }

    fn repeatable_login(&self, server: ServerName) -> Option<RepeatableLogin> {
        if !self.levels.is_shown_shell_reached_with_one_login() {
            return None;
        }
        let connection = self.levels.first().connection.as_ref()?;
        Some(RepeatableLogin {
            server,
            command: connection.command_to_repeat().cloned()?,
            folder: folder_on_server(&self.levels.shown().facts.folder),
        })
    }

    fn name_of_place(&self) -> String {
        match &self.levels.current().identity.location {
            ShellLocation::ThisComputer => THIS_COMPUTER.into(),
            ShellLocation::Distribution(_) => self.setup.shell.id.label(),
            ShellLocation::Server(server) => server.name.to_string(),
        }
    }
}

fn folder_on_server(folder: &Path) -> Option<PathBuf> {
    let is_known = folder.to_string_lossy().starts_with(ROOT_FOLDER);
    is_known.then(|| folder.into())
}
