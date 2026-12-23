use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use super::PaneSession;
use super::completing::CompletionState;
use super::levels::{LevelIdentity, LevelNumber, LevelSetup, ShellLevel, ShellLocation};
use super::remote_shell::{ShellElsewhere, with_enter_keys};
use super::stages::{INTERRUPT, Stage};
use crate::command_line::fish_files::FishFiles;
use crate::contract::colour_roles::ColourRole;
use crate::shells::adapter::CommandPainter;
use crate::shells::remote::adapter::RemoteShell;
use crate::shells::remote::connection::{
    AfterConnection, EndedConnection, Server, StartedConnection,
};
use crate::shells::remote::start::{Announcement, LoginShell};
use crate::terminal::messages::Message;
use crate::terminal::styled_text::StyledText;

const ANNOUNCEMENT: &str = "there";
const THIS_COMPUTER: &str = "this computer";
const LEAVE_FULL_SCREEN: &str = "\x1b[?1049l";
const USUAL_KEYS_AND_MOUSE: &str =
    "\x1b[?1l\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1004l\x1b[?1006l";
const VISIBLE_CURSOR: &str = "\x1b[?25h";
const USUAL_COLOURS: &str = "\x1b[0m";

#[derive(Clone, Debug)]
pub struct Connection {
    details: StartedConnection,
    has_announced_itself: bool,
}

impl Connection {
    const fn new(details: StartedConnection) -> Self {
        Self {
            details,
            has_announced_itself: false,
        }
    }

    const fn number(&self) -> &String {
        &self.details.number
    }

    fn waits_for(&self, message: &Message) -> bool {
        let is_announcement = message.kind == ANNOUNCEMENT && message.secret == *self.number();
        is_announcement && !self.has_announced_itself
    }

    fn announced_server(&mut self) -> Server {
        self.has_announced_itself = true;
        self.details.server.clone()
    }

    fn must_be_repeated_after(&self, ended: &EndedConnection) -> bool {
        !self.has_announced_itself && ended.may_be_a_refused_script()
    }
}

pub struct LevelsSetAside {
    connection: Connection,
    levels: Vec<ShellLevel>,
}

impl LevelsSetAside {
    fn new(connection: Connection, mut levels: Vec<ShellLevel>) -> Self {
        for level in &mut levels {
            level.fish = None;
            level.stage = Stage::while_set_aside(&level.stage);
        }
        Self { connection, levels }
    }

    fn has_secret(&self, secret: &str) -> bool {
        self.levels
            .iter()
            .any(|level| level.identity.secret == secret)
    }
}

impl ShellLevel {
    fn accepted_secrets(&self) -> Vec<String> {
        let numbers = self.connection.iter().map(Connection::number).cloned();
        let set_aside = self.set_aside.iter().flat_map(|aside| &aside.levels);
        [self.identity.secret.clone()]
            .into_iter()
            .chain(numbers)
            .chain(set_aside.flat_map(Self::accepted_secrets))
            .collect()
    }
}

impl PaneSession {
    pub(super) fn has_server_announced_itself(&self, message: &Message) -> bool {
        let connection = self.levels.current().connection.as_ref();
        connection.is_some_and(|connection| connection.waits_for(message))
    }

    pub(super) fn connection_begins(&mut self, sender: LevelNumber, message: &Message) {
        let Some(started) = StartedConnection::read(message) else {
            return;
        };
        let left = self.go_back_to(sender);
        self.forget_levels(left);
        self.forget_connection();
        self.shell_is_running();
        self.shell.accept(started.number.clone());
        self.levels.current_mut().connection = Some(Connection::new(started));
    }

    pub(super) fn enter_server(&mut self, message: &Message) {
        let connection = self.levels.current_mut().connection.as_mut();
        let announcement = Announcement::read(message);
        let (Some(connection), Some(announcement)) = (connection, announcement) else {
            return;
        };
        let server = Server {
            user: announcement.user.clone(),
            ..connection.announced_server()
        };
        self.shell
            .accept_instead(&message.secret, announcement.secret.clone());
        let login_shell = announcement.login_shell;
        let level = self.level_on(server, announcement);
        let number = level.identity.number;
        self.levels.add(level);
        self.forget_program_details();
        if login_shell != LoginShell::Other {
            self.start_fish(number);
        }
        self.type_hooks_on_server(login_shell);
    }

    fn level_on(&mut self, server: Server, announcement: Announcement) -> ShellLevel {
        let number = self.levels.next_number();
        let places = &self.setup.places;
        let pane_folder = places.folders.pane_messages(self.setup.launch.pane);
        let login_shell = announcement.login_shell;
        let mut level = ShellLevel::new(LevelSetup {
            identity: LevelIdentity {
                number,
                location: ShellLocation::Server(server),
                secret: announcement.secret,
                messages: FishFiles::folder_of_level(&pane_folder, number),
            },
            folder: PathBuf::new(),
            adapter: Box::new(RemoteShell::new(login_shell, announcement.home.clone())),
            completing: CompletionState::new(&places.bundled),
            inputs: self.setup.links.inputs.clone(),
        });
        level.facts.home = announcement.home;
        level.has_become_plain = login_shell == LoginShell::Other;
        level.elsewhere = Some(ShellElsewhere::starting(self.setup.options.patience));
        level
    }

    fn type_hooks_on_server(&mut self, login_shell: LoginShell) {
        let Err(error) = self.type_hooks(login_shell) else {
            return;
        };
        log::warn!("the files for a shell on a server could not be read: {error}");
        self.leave_current_server();
        self.shell.write(INTERRUPT);
    }

    fn leave_current_server(&mut self) {
        let left = self.go_back_to(self.levels.number_below_current());
        self.forget_levels(left);
    }

    pub(super) fn go_on_with_plain_ssh(&mut self, early_text: &str) {
        let typed_ahead = std::mem::take(&mut self.held_input);
        self.leave_current_server();
        self.shell.write(with_enter_keys(early_text));
        self.held_input = typed_ahead;
        self.release_held_input();
    }

    pub(super) fn connection_has_ended(&mut self, sender: LevelNumber, message: &Message) {
        let Some(ended) = EndedConnection::read(message) else {
            return;
        };
        if self.has_connection(sender, &ended.number) {
            let after = self.finish_connection(sender, ended);
            self.go_on_after_connection(&after);
        }
    }

    fn has_connection(&mut self, level: LevelNumber, number: &str) -> bool {
        let level = self.levels.numbered(level);
        let connection = level.and_then(|level| level.connection.as_ref());
        connection.is_some_and(|connection| connection.number() == number)
    }

    fn finish_connection(
        &mut self,
        sender: LevelNumber,
        ended: EndedConnection,
    ) -> AfterConnection {
        if ended.was_lost() {
            self.forget_waiting_input();
        }
        let left = self.go_back_to(sender);
        self.shell.stop_accepting(&ended.number);
        let connection = self.levels.current_mut().connection.take();
        let Some(connection) = connection else {
            return AfterConnection::without_a_line(ended);
        };
        if connection.must_be_repeated_after(&ended) {
            return after_a_refused_script(&connection, ended);
        }
        let was_ready = left.first().is_some_and(ShellLevel::has_been_ready);
        if ended.is_suspended() {
            self.set_aside(connection, left);
            return AfterConnection::without_a_line(ended);
        }
        self.forget_levels(left);
        let is_back_unexpectedly = ended.was_lost() && was_ready;
        AfterConnection {
            line: is_back_unexpectedly.then(|| self.line_after_a_lost_connection()),
            ..AfterConnection::without_a_line(ended)
        }
    }

    fn go_on_after_connection(&mut self, after: &AfterConnection) {
        let adapter = &mut self.levels.current_mut().adapter;
        let is_engine_painting = adapter.painter() == CommandPainter::Engine;
        let answer = adapter.go_on_after_connection(after);
        if let Some(line) = after.line.as_ref().filter(|_| is_engine_painting) {
            self.finish_open_line();
            self.show_output(format!("{line}\r\n").as_bytes());
        }
        self.shell.write(answer);
    }

    fn line_after_a_lost_connection(&self) -> String {
        let line = coloured_line(&format!("Back on {}.", self.name_of_shell()));
        if !self.shell.emulator.has_alternate_screen() {
            return line;
        }
        format!("{LEAVE_FULL_SCREEN}{USUAL_KEYS_AND_MOUSE}{VISIBLE_CURSOR}{USUAL_COLOURS}{line}")
    }

    fn name_of_shell(&self) -> String {
        match &self.levels.current().identity.location {
            ShellLocation::ThisComputer => THIS_COMPUTER.into(),
            ShellLocation::Distribution(_) => self.setup.shell.id.label(),
            ShellLocation::Server(server) => server.name.to_string(),
        }
    }

    pub(super) fn type_again(&self, message: &Message) {
        self.shell
            .write(with_enter_keys(&message.values().concat()));
    }

    pub(super) fn prompt_has_come_back(&mut self, sender: LevelNumber) {
        let left = self.go_back_to(sender);
        let Some(connection) = self.levels.current_mut().connection.take() else {
            self.forget_levels(left);
            return;
        };
        self.shell.stop_accepting(connection.number());
        if !left.is_empty() {
            self.set_aside(connection, left);
        }
    }

    fn set_aside(&mut self, connection: Connection, levels: Vec<ShellLevel>) {
        self.levels.current_mut().set_aside = Some(LevelsSetAside::new(connection, levels));
    }

    pub(super) fn bring_back_level_with(&mut self, secret: &str) {
        let level = self.levels.current_mut();
        let is_at_prompt = matches!(level.stage, Stage::Typing);
        let returns = |aside: &mut LevelsSetAside| !is_at_prompt && aside.has_secret(secret);
        let Some(aside) = level.set_aside.take_if(returns) else {
            return;
        };
        level.connection = Some(aside.connection);
        for level in aside.levels {
            self.bring_back(level);
        }
        self.report_place();
        self.report_activity();
    }

    fn bring_back(&mut self, mut level: ShellLevel) {
        let number = self.levels.next_number();
        level.use_new_number(number);
        self.levels.add(level);
        self.start_fish(number);
        if let Some(level) = self.levels.numbered(number) {
            level.renew_names_elsewhere();
        }
    }

    pub(super) fn leave_all_servers(&mut self) {
        let left = self.go_back_to(LevelNumber::FIRST);
        self.forget_levels(left);
        self.forget_connection();
    }

    fn forget_connection(&mut self) {
        let level = self.levels.current_mut();
        let connection = level.connection.take();
        let set_aside = level.set_aside.take();
        if let Some(connection) = connection {
            self.shell.stop_accepting(connection.number());
        }
        if let Some(set_aside) = set_aside {
            self.forget_levels(set_aside.levels);
        }
    }

    fn forget_levels(&mut self, levels: Vec<ShellLevel>) {
        for secret in levels.iter().flat_map(ShellLevel::accepted_secrets) {
            self.shell.stop_accepting(&secret);
        }
        for level in levels {
            let folder = level.identity.messages.clone();
            drop(level);
            let _ = fs::remove_dir_all(folder);
        }
    }

    fn go_back_to(&mut self, number: LevelNumber) -> Vec<ShellLevel> {
        if self.levels.is_current(number) {
            return Vec::new();
        }
        self.show_the_rest_of_current_level();
        let left = self.levels.go_back_to(number);
        self.view.waiting_submission = None;
        self.view.thaw();
        self.forget_program_details();
        self.report_place();
        self.report_activity();
        self.note_change();
        left
    }

    fn show_the_rest_of_current_level(&mut self) {
        let is_leaving = self.levels.current().stage.is_leaving();
        let typed_ahead = std::mem::take(&mut self.held_input);
        self.levels.current_mut().echo.stop_hiding(Instant::now());
        self.begin_running();
        self.leave_prompt_elsewhere();
        let held_output = self.levels.current_mut().echo.release();
        self.show_output(&held_output);
        self.expects_submission = false;
        if is_leaving {
            self.held_input = typed_ahead;
        }
    }
}

fn after_a_refused_script(connection: &Connection, ended: EndedConnection) -> AfterConnection {
    let server = &connection.details.server.name;
    let explanation = format!(
        "{server} can't run omegaTerm's command line. Connecting again without it. \
         You may have to log in again."
    );
    AfterConnection {
        connects_again: true,
        line: Some(coloured_line(&explanation)),
        ..AfterConnection::without_a_line(ended)
    }
}

fn coloured_line(text: &str) -> String {
    let mut line = StyledText::default();
    line.add_coloured(text, ColourRole::Foreground);
    line.finish()
}
