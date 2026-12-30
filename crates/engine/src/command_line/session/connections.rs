use std::fs::{self, Metadata};
#[cfg(unix)]
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::Instant;

use super::PaneSession;
use super::completing::CompletionState;
use super::levels::{LevelIdentity, LevelNumber, LevelSetup, ShellLevel, ShellLocation};
use super::remote_shell::{ShellElsewhere, with_enter_keys};
use super::shell_side::ready_shell;
use super::stages::{INTERRUPT, Stage};
use crate::command_line::fish_files::FishFiles;
use crate::command_line::prompt::PromptUser;
use crate::contract::colour_roles::ColourRole;
use crate::shells::adapter::CommandPainter;
use crate::shells::remote::adapter::adapter_elsewhere;
use crate::shells::remote::connection::{
    AfterConnection, AnnouncedShell, EndedConnection, FurtherShell, Server, is_stopped,
};
use crate::shells::remote::start::{Announcement, LoginShell};
use crate::terminal::messages::Message;
use crate::terminal::styled_text::StyledText;

const ANNOUNCEMENT: &str = "there";
const READY: &str = "ready";
const UNSUPPORTED_SHELL: &str = "This shell is neither bash, zsh nor sh, \
     so omegaTerm's command line doesn't work in it.";
const PUBLIC_FOLDER: &str = "/tmp";
const START_FOLDER_PREFIX: &str = "omegaterm-start.";
const START_FILE: &str = "start";
const NOTE_OF_START_FOLDER: &str = "start-folder";

#[derive(Clone, Debug)]
pub struct Connection {
    announced: AnnouncedShell,
    command_to_repeat: Option<String>,
    wanted_folder: Option<PathBuf>,
    began: Instant,
    has_announced_itself: bool,
}

impl Connection {
    fn new(announced: AnnouncedShell) -> Self {
        Self {
            announced,
            command_to_repeat: None,
            wanted_folder: None,
            began: Instant::now(),
            has_announced_itself: false,
        }
    }

    pub const fn command_to_repeat(&self) -> Option<&String> {
        self.command_to_repeat.as_ref()
    }

    pub const fn began(&self) -> Instant {
        self.began
    }

    const fn number(&self) -> &String {
        &self.announced.number
    }

    pub const fn shell(&self) -> &FurtherShell {
        &self.announced.shell
    }

    fn waits_for(&self, message: &Message) -> bool {
        let is_announcement = message.kind == ANNOUNCEMENT && message.secret == *self.number();
        is_announcement && !self.has_announced_itself
    }

    const fn can_be_stopped_before_it_announces_itself(&self) -> bool {
        self.shell().is_of_other_user() && !self.has_announced_itself
    }

    fn must_be_repeated_after(&self, ended: &EndedConnection) -> bool {
        !self.has_announced_itself && self.shell().may_have_refused_the_script(ended)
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

    fn accepted_secrets(&self) -> Vec<String> {
        let of_levels = self.levels.iter().flat_map(ShellLevel::accepted_secrets);
        [self.connection.number().clone()]
            .into_iter()
            .chain(of_levels)
            .collect()
    }
}

pub struct EndOfShell {
    pub connection: Connection,
    pub ended: EndedConnection,
    levels: Vec<ShellLevel>,
}

impl EndOfShell {
    pub fn was_shell_ready(&self) -> bool {
        self.levels.first().is_some_and(ShellLevel::has_been_ready)
    }
}

impl ShellLevel {
    fn accepted_secrets(&self) -> Vec<String> {
        let numbers = self.connection.iter().map(Connection::number).cloned();
        let set_aside = self.set_aside.iter();
        [self.identity.secret.clone()]
            .into_iter()
            .chain(numbers)
            .chain(set_aside.flat_map(LevelsSetAside::accepted_secrets))
            .collect()
    }

    fn is_continuing_a_stopped_call(&self, message: &Message) -> bool {
        let is_at_prompt = matches!(self.stage, Stage::Typing);
        let set_aside = self.set_aside.as_ref().filter(|_| !is_at_prompt);
        set_aside.is_some_and(|aside| aside.connection.waits_for(message))
    }

    fn take_announced_connection(&mut self, message: &Message) -> Option<FurtherShell> {
        if self.is_continuing_a_stopped_call(message) {
            self.connection = self.set_aside.take().map(|aside| aside.connection);
        }
        let connection = self.connection.as_mut()?;
        connection.has_announced_itself = true;
        Some(connection.shell().clone())
    }

    fn take_wanted_folder(&mut self) -> PathBuf {
        let connection = self.connection.as_mut();
        connection
            .and_then(|connection| connection.wanted_folder.take())
            .unwrap_or_default()
    }
}

impl PaneSession {
    pub(super) fn is_further_shell_announcing_itself(&self, message: &Message) -> bool {
        let level = self.levels.current();
        let connection = level.connection.as_ref();
        let is_awaited = connection.is_some_and(|connection| connection.waits_for(message));
        is_awaited || level.is_continuing_a_stopped_call(message)
    }

    pub(super) fn connection_begins(
        &mut self,
        sender: LevelNumber,
        announced: Option<AnnouncedShell>,
    ) {
        let Some(announced) = announced else {
            return;
        };
        let left = self.go_back_to(sender);
        self.forget_levels(left);
        self.forget_connection();
        self.shell_is_running();
        self.shell.accept(announced.number.clone());
        let connection = Connection {
            command_to_repeat: self.command_to_repeat(&announced),
            wanted_folder: self.take_folder_for(&announced),
            ..Connection::new(announced)
        };
        self.note_beginning_login(connection.shell());
        self.levels.current_mut().connection = Some(connection);
    }

    pub(super) fn enter_further_shell(&mut self, message: &Message) {
        let Some(mut announcement) = Announcement::read(message) else {
            return;
        };
        let level = self.levels.current_mut();
        let Some(shell) = level.take_announced_connection(message) else {
            return;
        };
        let busybox_user_switch =
            shell.is_of_other_user() && announcement.login_shell == LoginShell::BusyBox;
        if busybox_user_switch {
            announcement.login_shell = LoginShell::UnusableSh;
        }
        let wanted_folder = level.take_wanted_folder();
        self.shell
            .accept_instead(&message.secret, announcement.secret.clone());
        let login_shell = announcement.login_shell;
        if shell.is_of_other_user() && login_shell == LoginShell::Other {
            self.show_line(&coloured_line(UNSUPPORTED_SHELL));
        }
        let identity = self.identity_of(shell, &announcement);
        let mut level = self.level_with(identity, announcement);
        level.start_folder = wanted_folder;
        let number = level.identity.number;
        self.levels.add(level);
        self.forget_program_details();
        if login_shell.has_hooks() {
            self.start_fish(number);
        }
        self.type_hooks_into_further_shell(login_shell);
    }

    fn identity_of(&mut self, shell: FurtherShell, announcement: &Announcement) -> LevelIdentity {
        let number = self.levels.next_number();
        let folders = &self.setup.places.folders;
        let pane_folder = folders.pane_messages(self.setup.launch.pane);
        let user = announcement.user.clone();
        let own_name = self.levels.first().identity.user.name.clone();
        let identity = LevelIdentity {
            number,
            location: self.levels.current().identity.location.clone(),
            user: PromptUser::compared_with(&own_name, user.clone()),
            is_switched_user: false,
            secret: announcement.secret.clone(),
            messages: FishFiles::folder_of_level(&pane_folder, number),
        };
        match shell {
            FurtherShell::OnServer(server) => LevelIdentity {
                location: ShellLocation::Server(Server { user, ..server }),
                ..identity
            },
            FurtherShell::OfOtherUser(_) => LevelIdentity {
                is_switched_user: true,
                ..identity
            },
        }
    }

    fn level_with(&self, identity: LevelIdentity, announcement: Announcement) -> ShellLevel {
        let login_shell = announcement.login_shell;
        let mut level = ShellLevel::new(LevelSetup {
            identity,
            folder: PathBuf::new(),
            adapter: adapter_elsewhere(login_shell, announcement.home.clone()),
            completing: CompletionState::new(&self.setup.places.bundled),
            inputs: self.setup.links.inputs.clone(),
        });
        level.facts.home = announcement.home;
        level.has_become_plain = !login_shell.has_hooks();
        level.elsewhere = Some(ShellElsewhere::starting(self.setup.options.patience));
        level
    }

    fn type_hooks_into_further_shell(&mut self, login_shell: LoginShell) {
        let Err(error) = self.type_hooks(login_shell) else {
            return;
        };
        log::warn!("the files for a further shell could not be read: {error}");
        self.leave_current_level();
        self.shell.write(INTERRUPT);
    }

    fn leave_current_level(&mut self) {
        let left = self.go_back_to(self.levels.number_below_current());
        self.forget_levels(left);
        self.forget_login_notice();
    }

    pub(super) fn go_on_with_plain_shell(&mut self) {
        let typed_ahead = std::mem::take(&mut self.held_input);
        self.leave_current_level();
        self.held_input = typed_ahead;
        self.release_held_input();
    }

    pub(super) fn connection_has_ended(&mut self, sender: LevelNumber, message: &Message) {
        let Some(ended) = EndedConnection::read(message) else {
            return;
        };
        let Some(connection) = self.take_connection(sender, &ended.number) else {
            return;
        };
        if connection.shell().was_lost(&ended) {
            self.forget_waiting_input();
        }
        let expects_answer = connection.shell().expects_an_answer_after(&ended);
        let end = EndOfShell {
            connection,
            ended,
            levels: self.go_back_to(sender),
        };
        self.note_ended_login(&end);
        let after = self.finish_connection(end);
        if expects_answer {
            self.go_on_after_connection(&after);
        }
    }

    fn take_connection(&mut self, level: LevelNumber, number: &str) -> Option<Connection> {
        let level = self.levels.numbered(level)?;
        level
            .connection
            .take_if(|connection| connection.number() == number)
    }

    fn finish_connection(&mut self, end: EndOfShell) -> AfterConnection {
        let was_ready = end.was_shell_ready();
        let EndOfShell {
            connection,
            ended,
            levels,
        } = end;
        if ended.is_suspended() {
            self.set_aside(connection, levels);
            return AfterConnection::without_a_line(ended);
        }
        self.shell.stop_accepting(connection.number());
        if connection.must_be_repeated_after(&ended) {
            return after_a_refused_script(&connection, ended);
        }
        let is_back_unexpectedly = connection.shell().was_lost(&ended) && was_ready;
        self.forget_levels(levels);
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
            self.show_line(line);
        }
        self.shell.write(answer);
    }

    fn show_line(&mut self, line: &str) {
        self.finish_open_line();
        self.show_output(format!("{line}\r\n").as_bytes());
    }

    pub(super) fn type_again(&self, message: &Message) {
        self.shell
            .write(with_enter_keys(&message.values().concat()));
    }

    pub(super) fn prompt_has_come_back(&mut self, sender: LevelNumber, message: &Message) {
        let left = self.go_back_to(sender);
        let Some(connection) = self.levels.current_mut().connection.take() else {
            self.forget_levels(left);
            return;
        };
        self.forget_login_notice();
        if connection.can_be_stopped_before_it_announces_itself() {
            self.keep_if_stopped(connection, message);
            return;
        }
        self.shell.stop_accepting(connection.number());
        if !left.is_empty() {
            self.set_aside(connection, left);
        }
    }

    fn keep_if_stopped(&mut self, connection: Connection, message: &Message) {
        let is_status_known = message.kind == READY;
        if !is_status_known {
            self.levels.current_mut().connection = Some(connection);
            return;
        }
        if ready_shell(message).status.is_some_and(is_stopped) {
            self.set_aside(connection, Vec::new());
            return;
        }
        self.shell.stop_accepting(connection.number());
    }

    fn set_aside(&mut self, connection: Connection, levels: Vec<ShellLevel>) {
        if !connection.can_be_stopped_before_it_announces_itself() {
            self.shell.stop_accepting(connection.number());
        }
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

    pub(super) fn leave_all_further_shells(&mut self) {
        let left = self.go_back_to(LevelNumber::FIRST);
        self.forget_levels(left);
        self.forget_connection();
        self.forget_login_notice();
        self.repeated_login = None;
    }

    fn forget_connection(&mut self) {
        let level = self.levels.current_mut();
        let connection = level.connection.take();
        let set_aside = level.set_aside.take();
        if let Some(connection) = connection {
            self.shell.stop_accepting(connection.number());
        }
        if let Some(set_aside) = set_aside {
            self.shell.stop_accepting(set_aside.connection.number());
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

    pub(super) fn stop_shell(&mut self) {
        self.shell.stop();
        let folders = &self.setup.places.folders;
        remove_start_file_noted_in(&folders.pane_messages(self.setup.launch.pane));
    }
}

fn remove_start_file_noted_in(messages: &Path) {
    let Ok(note) = fs::read_to_string(messages.join(NOTE_OF_START_FOLDER)) else {
        return;
    };
    let start_folder = Path::new(note.trim_end());
    let may_be_removed =
        is_start_folder(start_folder) && is_real_folder_of_person(start_folder, messages);
    if may_be_removed {
        let _ = fs::remove_file(start_folder.join(START_FILE));
        let _ = fs::remove_dir(start_folder);
    }
}

fn is_real_folder_of_person(folder: &Path, private_folder: &Path) -> bool {
    let Ok(found) = fs::symlink_metadata(folder) else {
        return false;
    };
    found.is_dir() && has_owner_of(&found, private_folder)
}

#[cfg(unix)]
fn has_owner_of(found: &Metadata, private_folder: &Path) -> bool {
    fs::metadata(private_folder).is_ok_and(|private| private.uid() == found.uid())
}

#[cfg(windows)]
fn has_owner_of(_found: &Metadata, _private_folder: &Path) -> bool {
    true
}

fn is_start_folder(folder: &Path) -> bool {
    let is_public = folder.parent() == Some(Path::new(PUBLIC_FOLDER));
    let name = folder.file_name().map(|name| name.to_string_lossy());
    is_public && name.is_some_and(|name| name.starts_with(START_FOLDER_PREFIX))
}

fn after_a_refused_script(connection: &Connection, ended: EndedConnection) -> AfterConnection {
    let explanation = connection.shell().explanation_after_a_refused_script();
    AfterConnection {
        connects_again: true,
        line: Some(coloured_line(&explanation)),
        ..AfterConnection::without_a_line(ended)
    }
}

pub(super) fn coloured_line(text: &str) -> String {
    let mut line = StyledText::default();
    line.add_coloured(text, ColourRole::Foreground);
    line.finish()
}
