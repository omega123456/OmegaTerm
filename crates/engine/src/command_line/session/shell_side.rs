use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::completing::CompletionState;
use super::levels::{
    Answer, AnswerSender, LevelIdentity, LevelNumber, LevelSetup, ReportedCommand, ShellLevel,
    ShellLocation,
};
use super::remote_shell::ShellElsewhere;
use super::stages::{ReadyShell, Stage};
use super::{OutputSource, PaneOutput, PaneSession, SessionLinks, SessionSetup};
use crate::command_line::fish_files::FishFiles;
use crate::command_line::hidden_fish::HiddenFish;
use crate::command_line::prompt::PromptUser;
use crate::contract::activity::ExitStatus;
use crate::contract::colour_roles::ColourRole;
use crate::contract::events::PaneEvent;
use crate::contract::shells::Platform;
use crate::contract::snapshot::PaneSize;
use crate::shells::adapter::{ShellAdapter, ShellSetup, adapter_for};
use crate::shells::catalogue::is_installed;
use crate::shells::environment::account_name;
use crate::shells::names::ShellNames;
use crate::shells::plain::PlainShell;
use crate::shells::remote::connection::AnnouncedShell;
use crate::shells::remote::linux_folder::{ReportedFolder, WantedFolder};
use crate::shells::remote::questions::ShellChoices;
use crate::shells::secret::new_secret;
use crate::terminal::emulator::{Emulator, EmulatorSetup, Reaction};
use crate::terminal::messages::{Message, Scanner, StandardMessage, StreamPiece};
use crate::terminal::pseudo_terminal::{OutputReceiver, ProgramEnd, PseudoTerminal};
use crate::terminal::styled_text::StyledText;

const MESSAGES_AT_A_PROMPT: [&str; 3] = ["names", "place", "ready"];
const TIME_FOR_A_LEAVING_KEY: Duration = Duration::from_secs(2);

pub struct ShellSide {
    pub emulator: Emulator,
    terminal: Option<PseudoTerminal>,
    scanner: Scanner,
}

impl ShellSide {
    pub fn new(setup: &SessionSetup) -> Self {
        Self {
            emulator: Emulator::new(EmulatorSetup {
                size: setup.size,
                scrollback_lines: setup.options.scrollback_lines,
                palette: Arc::clone(&setup.palette),
            }),
            terminal: None,
            scanner: Scanner::new(String::new()),
        }
    }

    pub fn expect_prompt(&mut self, token: &str, confirmed: Message) {
        self.scanner.expect_prompt(token, confirmed);
    }

    pub fn accept(&mut self, secret: String) {
        self.scanner.accept(secret);
    }

    pub fn accept_instead(&mut self, earlier: &str, secret: String) {
        self.scanner.stop_accepting(earlier);
        self.scanner.accept(secret);
    }

    pub fn stop_accepting(&mut self, secret: &str) {
        self.scanner.stop_accepting(secret);
    }

    pub fn write(&self, bytes: impl Into<Vec<u8>>) {
        let bytes = bytes.into();
        if let Some(terminal) = self.terminal.as_ref().filter(|_| !bytes.is_empty()) {
            terminal.type_in(bytes);
        }
    }

    fn reply(&self, replies: String) {
        if let Some(terminal) = self.terminal.as_ref().filter(|_| !replies.is_empty()) {
            terminal.reply(replies);
        }
    }

    pub fn resize(&mut self, size: PaneSize) {
        self.emulator.resize(size);
        if let Some(terminal) = &self.terminal {
            terminal.resize(size);
        }
    }

    pub fn stop(&mut self) {
        self.terminal = None;
    }

    pub fn program(&self) -> Option<u32> {
        self.terminal.as_ref()?.program()
    }

    pub fn foreground_group(&self) -> Option<u32> {
        self.terminal.as_ref()?.foreground_group()
    }

    pub fn known_programs(&self) -> Option<Vec<u32>> {
        self.terminal.as_ref()?.known_programs()
    }

    pub fn has_running_program(&self) -> bool {
        self.terminal
            .as_ref()
            .is_some_and(PseudoTerminal::has_running_program)
    }
}

impl SessionSetup {
    pub(super) fn first_level(&self, pane_folder: &Path) -> io::Result<ShellLevel> {
        let identity = LevelIdentity {
            number: LevelNumber::FIRST,
            location: ShellLocation::of(&self.shell.id),
            user: PromptUser::at_home(account_name()),
            is_switched_user: false,
            secret: new_secret().map_err(io::Error::other)?,
            messages: FishFiles::folder_of_level(pane_folder, LevelNumber::FIRST),
        };
        let folder = self.launch.folder.clone();
        Ok(ShellLevel::new(LevelSetup {
            adapter: adapter_for(self.shell_setup(&identity, folder.clone())),
            identity,
            folder,
            completing: CompletionState::new(&self.places.bundled),
            inputs: self.links.inputs.clone(),
        }))
    }

    fn shell_setup(&self, identity: &LevelIdentity, folder: PathBuf) -> ShellSetup {
        let answers = AnswerSender {
            level: identity.number,
            inputs: self.links.inputs.clone(),
        };
        ShellSetup {
            shell: self.shell.clone(),
            folder,
            home: self.places.home.clone(),
            messages: identity.messages.clone(),
            conversations: self.places.folders.conversations(),
            scripts: self.places.bundled.shell_scripts(),
            secret: identity.secret.clone(),
            receive_link: Arc::new(move |message| answers.send(Answer::Link(message))),
        }
    }
}

impl ShellLevel {
    fn output_to_show(&mut self, bytes: Vec<u8>) -> Vec<u8> {
        let now = Instant::now();
        if self.stage.is_running() {
            return self.echo.pass_without_holding(bytes, now);
        }
        self.echo.pass(bytes, now)
    }
}

pub fn send_output_of(source: OutputSource, links: &SessionLinks) -> OutputReceiver {
    let outputs = links.outputs.clone();
    Arc::new(move |output| {
        let _ = outputs.send(PaneOutput { source, output });
    })
}

impl PaneSession {
    pub(super) fn start_shell(&mut self) {
        let launched = self.prepare_level().and_then(|()| self.launch_shell());
        match launched {
            Ok(terminal) => self.shell.terminal = Some(terminal),
            Err(error) => self.show_not_started(&error),
        }
        self.report_activity();
        self.note_change();
    }

    fn prepare_level(&mut self) -> io::Result<()> {
        let level = self.levels.current_mut();
        let starts_elsewhere = level.has_files_elsewhere() && !level.has_become_plain;
        if starts_elsewhere {
            level.identity.secret = new_secret().map_err(io::Error::other)?;
        }
        level.elsewhere =
            starts_elsewhere.then(|| ShellElsewhere::starting(self.setup.options.patience));
        level.start_folder = WantedFolder {
            shell: &self.setup.shell.id,
            folder: &level.facts.folder,
            otherwise: &level.start_folder,
        }
        .start_folder();
        let setup = self
            .setup
            .shell_setup(&level.identity, level.start_folder.clone());
        level.start_again_with(adapter_for_level(level.has_become_plain, setup));
        self.shell.scanner = Scanner::new(level.identity.secret.clone());
        self.pass_on_choices();
        Ok(())
    }

    pub(super) fn report_activity(&mut self) {
        let activity = self.levels.shown().stage.activity();
        self.events.activity_changed(&activity);
    }

    fn launch_shell(&mut self) -> io::Result<PseudoTerminal> {
        let program = &self.setup.shell.program;
        if !is_installed(program) {
            let reason = format!("{} is missing", program.display());
            return Err(io::Error::new(io::ErrorKind::NotFound, reason));
        }
        let command = self.levels.current_mut().adapter.launch()?;
        let send_output = send_output_of(OutputSource::Shell, &self.setup.links);
        PseudoTerminal::start(command, self.setup.size, send_output).map_err(io::Error::other)
    }

    fn show_not_started(&mut self, error: &io::Error) {
        self.levels.current_mut().stage = Stage::Ended(ExitStatus(1));
        self.report_not_started(error.to_string());
        self.show_last_line(&format!("could not be started: {error}."));
    }

    pub(super) fn pass_on_choices(&self) {
        let fishes = self.levels.all().filter_map(|level| level.fish.as_ref());
        for files in fishes.map(HiddenFish::files) {
            pass_on(self.setup.options.choices, files);
        }
    }

    pub(super) fn take_shell_output(&mut self, bytes: &[u8]) {
        self.shell.scanner.add(bytes);
        while self.take_pieces_up_to_a_message() {}
        self.redraw_prompt();
        self.expect_program_change();
    }

    fn take_pieces_up_to_a_message(&mut self) -> bool {
        let pieces = self.shell.scanner.pieces_up_to_a_message();
        let has_pieces = !pieces.is_empty();
        for piece in pieces {
            self.take_piece(piece);
        }
        has_pieces
    }

    fn take_piece(&mut self, piece: StreamPiece) {
        match piece {
            StreamPiece::Screen(bytes) => self.show_without_echo(bytes),
            StreamPiece::Message(message) => self.take_shell_message(&message),
            StreamPiece::Standard(message) => self.take_standard_message(message),
        }
    }

    fn show_without_echo(&mut self, bytes: Vec<u8>) {
        let level = self.levels.current_mut();
        let bytes = level.hold_while_asking(bytes);
        let shown = level.output_to_show(bytes);
        self.show_output(&shown);
    }

    pub(super) fn show_output(&mut self, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        let reaction = self.shell.emulator.show(bytes);
        self.facts.last_output = Some(Instant::now());
        self.react_to_output(reaction);
    }

    pub(super) fn react_to_output(&mut self, reaction: Reaction) {
        let history_lines = self.shell.emulator.history_lines();
        self.view.note_output(&reaction, history_lines);
        self.shell.reply(reaction.replies);
        if let Some(title) = reaction.title {
            self.use_title(title);
        }
        if reaction.has_rung {
            self.events.send(PaneEvent::BellRang);
        }
        self.note_change();
    }

    fn take_shell_message(&mut self, message: &Message) {
        if self.is_further_shell_announcing_itself(message) {
            self.enter_further_shell(message);
            return;
        }
        self.bring_back_level_with(&message.secret);
        let Some(sender) = self.levels.number_of_secret(&message.secret) else {
            return;
        };
        let is_allowed = self
            .levels
            .numbered(sender)
            .is_some_and(|level| level.adapter.may_send(&message.kind));
        if !is_allowed {
            return;
        }
        match message.kind.as_str() {
            "connecting" => self.connection_begins(sender, AnnouncedShell::on_server(message)),
            "switching" => self.connection_begins(sender, AnnouncedShell::of_other_user(message)),
            "disconnected" => self.connection_has_ended(sender, message),
            _ => self.take_message_of_level(sender, message),
        }
    }

    fn take_message_of_level(&mut self, sender: LevelNumber, message: &Message) {
        let is_at_its_prompt = MESSAGES_AT_A_PROMPT.contains(&message.kind.as_str());
        if is_at_its_prompt {
            self.prompt_has_come_back(sender, message);
        }
        if !self.levels.is_current(sender) {
            return;
        }
        if self.levels.current().elsewhere.is_some() {
            self.take_message_from_elsewhere(message);
            return;
        }
        match message.kind.as_str() {
            "ready" => self.shell_is_ready(ready_shell(message)),
            "prompt" => self.take_cmd_prompt(&message.body),
            "entered" => self.levels.current_mut().echo.entered(Instant::now()),
            "running" => self.shell_is_running(),
            "unfinished" => self.shell_is_unfinished(),
            "names" => self.read_names(),
            "typed" => self.type_again(message),
            "first-prompt" => self.write_plain_first_command(),
            "command" => {
                let text = message.values().into_iter().next();
                self.levels.current_mut().reported_command = ReportedCommand::new(text);
            }
            "command-ended" => {
                self.levels.current_mut().reported_command = ReportedCommand::default();
            }
            _ => {}
        }
    }

    fn take_cmd_prompt(&mut self, folder: &str) {
        let folder = PathBuf::from(folder);
        let is_expected = matches!(
            self.levels.current().stage,
            Stage::Starting | Stage::Running(_)
        );
        if !is_expected || !folder.is_dir() {
            return;
        }
        self.know_cmd_names();
        self.shell_is_ready(ReadyShell {
            status: None,
            folder,
            shell_prompt: String::new(),
        });
    }

    pub(super) fn shell_is_running(&mut self) {
        let is_submitted = matches!(self.levels.current().stage, Stage::Submitted(_));
        if is_submitted {
            self.begin_running();
            return;
        }
        self.follow_unasked_command();
    }

    fn read_names(&mut self) {
        let level = self.levels.current_mut();
        let file = FishFiles::of_folder(&level.identity.messages).names();
        match fs::read(file) {
            Ok(records) => {
                level.know_names(ShellNames::from_records(&String::from_utf8_lossy(&records)));
            }
            Err(error) => log::warn!("the names of a shell could not be read: {error}"),
        }
    }

    pub(super) fn power_shell_is_unfinished(&mut self) {
        let level = self.levels.current_mut();
        let Stage::Submitted(submission) = &level.stage else {
            return;
        };
        let text = submission.command.text.clone();
        level.echo.release();
        self.continue_typing(text);
    }

    fn take_standard_message(&mut self, message: StandardMessage) {
        if let StandardMessage::Progress(report) = message {
            self.use_progress(report);
            return;
        }
        if self.levels.current().fish.is_some() {
            return;
        }
        match message {
            StandardMessage::Folder(folder) => self.use_reported_folder(&folder),
            StandardMessage::PromptStarted => {
                self.levels.current_mut().reported_command.note_prompt();
            }
            StandardMessage::CommandStarted(text) => {
                self.levels
                    .current_mut()
                    .reported_command
                    .note_started_command();
                self.facts.reports_commands = true;
                self.forget_program_details();
                self.note_plain_command(true, text);
            }
            StandardMessage::CommandFinished(status) => self.finish_plain_command(status),
            StandardMessage::Progress(_) => {}
        }
    }

    fn use_reported_folder(&mut self, folder: &Path) {
        let level = self.levels.current();
        let is_elsewhere = level.has_files_elsewhere();
        let reported = ReportedFolder {
            folder,
            current_folder: &level.facts.folder,
            is_elsewhere,
        };
        let Some(folder) = reported.usable_on(Platform::current()) else {
            return;
        };
        if is_elsewhere || folder.is_dir() {
            self.use_folder(folder);
        }
    }

    pub(super) fn finish_late_updates(&mut self, now: Instant) {
        let is_shell_late = self
            .shell
            .emulator
            .unfinished_update_ends()
            .is_some_and(|end| end <= now);
        if is_shell_late {
            let reaction = self.shell.emulator.finish_update();
            self.react_to_output(reaction);
        }
        self.finish_late_fish_updates(now);
    }

    pub(super) fn shell_ended(&mut self, end: &ProgramEnd) {
        let status = end.exit_status;
        if self.starts_plainly_instead(status) {
            self.cancel_strict_first_command(
                crate::contract::project_commands::LaunchNotRunReason::ReadinessUncertain,
            );
            return;
        }
        self.cancel_strict_first_command(
            crate::contract::project_commands::LaunchNotRunReason::ReadinessUncertain,
        );
        self.leave_all_further_shells();
        self.leave_prompt_elsewhere();
        let held_output = self.levels.current_mut().echo.release();
        self.show_output(&held_output);
        let was_asked_to_leave = end.signal.is_none() && self.was_asked_to_leave();
        let has_ended_normally = status.is_success() || was_asked_to_leave;
        self.levels.current_mut().stage = Stage::Ended(status);
        self.forget_waiting_input();
        self.stop_shell();
        if has_ended_normally {
            self.end_session(status);
            return;
        }
        self.show_last_line(&happening(end));
        self.report_activity();
        self.note_change();
    }

    fn was_asked_to_leave(&self) -> bool {
        let has_pressed_key = self
            .facts
            .last_leaving_key
            .is_some_and(|pressed| pressed.elapsed() < TIME_FOR_A_LEAVING_KEY);
        self.levels.current().stage.is_leaving() || has_pressed_key
    }

    fn show_last_line(&mut self, happening: &str) {
        let shell = self.setup.shell.id.label();
        self.finish_open_line();
        let mut text = StyledText::default();
        text.add_coloured(&format!("{shell} {happening}"), ColourRole::Red);
        text.add_coloured(" Press Enter to start it again.", ColourRole::Foreground);
        self.show_output(format!("{}\r\n", text.finish()).as_bytes());
    }

    pub(super) fn finish_open_line(&mut self) {
        if !self.shell.emulator.is_cursor_at_line_start() {
            self.show_output(b"\r\n");
        }
    }
}

fn adapter_for_level(is_plain: bool, setup: ShellSetup) -> Box<dyn ShellAdapter> {
    if is_plain {
        return Box::new(PlainShell::new(setup));
    }
    adapter_for(setup)
}

fn pass_on(choices: ShellChoices, files: &FishFiles) {
    for marker in choices.markers() {
        if let Err(error) = set_marker(&files.marker(marker), marker.is_on) {
            log::warn!("a setting could not be passed to a shell: {error}");
        }
    }
}

fn set_marker(marker: &Path, is_wanted: bool) -> io::Result<()> {
    if is_wanted {
        return fs::write(marker, "");
    }
    if marker.exists() {
        return fs::remove_file(marker);
    }
    Ok(())
}

fn happening(end: &ProgramEnd) -> String {
    end.signal.as_ref().map_or_else(
        || format!("stopped with exit status {}.", end.exit_status.0),
        |signal| format!("was stopped by a signal ({signal})."),
    )
}

pub(super) fn ready_shell(message: &Message) -> ReadyShell {
    let mut values = message.values().into_iter();
    let status = values.next().and_then(|status| status.parse().ok());
    ReadyShell {
        status: status.map(ExitStatus),
        folder: PathBuf::from(values.next().unwrap_or_default()),
        shell_prompt: values.next().unwrap_or_default(),
    }
}
