use super::PaneSession;
use super::connections::coloured_line;
use super::levels::ShellLocation;

const THIS_COMPUTER: &str = "this computer";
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

    fn name_of_place(&self) -> String {
        match &self.levels.current().identity.location {
            ShellLocation::ThisComputer => THIS_COMPUTER.into(),
            ShellLocation::Distribution(_) => self.setup.shell.id.label(),
            ShellLocation::Server(server) => server.name.to_string(),
        }
    }
}
