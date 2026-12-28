use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use portable_pty::CommandBuilder;
use thiserror::Error;

use super::completions::TypedText;
use super::fish_files::FishFiles;
use super::names_for_fish::NamesForFish;
use super::outbox::{AfterFailedWrite, Delivery, FishMessage, Outbox, OutgoingItem};
use super::painted_command::{CommandStart, DrawnCommand};
use crate::contract::colours::ColourPalette;
use crate::contract::snapshot::{CommandLineSnapshot, Cursor, PaneSize};
use crate::folders::{BundledFolders, PersonalFolders, create_private_folder};
use crate::shells::environment::{FOLDER_VARIABLE, SECRET_VARIABLE, describe_terminal};
use crate::shells::names::{ShellNames, quoted_for_fish};
use crate::shells::posix_paths::{path_for_fish, path_from_fish};
use crate::terminal::emulator::{Emulator, EmulatorSetup, Reaction};
use crate::terminal::messages::{Message, Scanner, StreamPiece};
use crate::terminal::pseudo_terminal::{NotStarted, OutputReceiver, PseudoTerminal};

const READ_MESSAGE_KEY: &[u8] = b"\x1e";
const LONGEST_RESIZE_PAUSE: Duration = Duration::from_millis(100);
const SCRIPT_FILE: &str = "input-box.fish";
const GENERATED_COMPLETIONS: &str = "fish/generated_completions";
const EMPTY_FOLDER: &str = "empty";
const DRAWS_LIST_VARIABLE: &str = "OMEGATERM_DRAWS_LIST";
const OWN_BINDINGS_VARIABLE: &str = "OMEGATERM_INPUT_FISH";
const HISTORY_ELSEWHERE_VARIABLE: &str = "OMEGATERM_HISTORY_ELSEWHERE";
const LINES_FOR_LONG_COMMANDS: usize = 1000;

#[derive(Clone)]
pub struct FishSetup {
    pub folders: PersonalFolders,
    pub bundled: BundledFolders,
    pub home: PathBuf,
    pub start_folder: PathBuf,
    pub messages: PathBuf,
    pub secret: String,
    pub engine_draws_list: bool,
    pub size: PaneSize,
    pub palette: Arc<ColourPalette>,
}

#[derive(Debug, Error)]
pub enum FishNotStarted {
    #[error("the files of the command line could not be written: {0}")]
    FilesNotWritten(#[from] io::Error),
    #[error("the command line could not be started: {0}")]
    ProgramNotStarted(#[from] NotStarted),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FishRequest {
    Started,
    Submit(String),
    Complete(TypedText),
    ClearScreen,
    ChangeFolder(PathBuf),
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum PromptState {
    #[default]
    Outdated,
    Requested,
    Received,
    Drawn,
}

#[derive(Clone, Copy, Debug, Default)]
struct DrawnPrompt {
    line: i32,
    command_start: Option<LinePosition>,
}

#[derive(Clone, Copy, Debug)]
struct LinePosition {
    line: i32,
    column: usize,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum ResizePause {
    #[default]
    Ready,
    WaitingForPrompt(Instant),
    WaitingForCursorReply(Instant),
    WaitingForReplyAck(Instant),
}

impl ResizePause {
    fn begin(now: Instant) -> Self {
        Self::WaitingForPrompt(now + LONGEST_RESIZE_PAUSE)
    }

    const fn is_waiting(self) -> bool {
        !matches!(self, Self::Ready)
    }

    const fn due(self) -> Option<Instant> {
        match self {
            Self::Ready => None,
            Self::WaitingForPrompt(due)
            | Self::WaitingForCursorReply(due)
            | Self::WaitingForReplyAck(due) => Some(due),
        }
    }

    const fn after_prompt(self) -> Self {
        match self {
            Self::WaitingForPrompt(due) if cfg!(windows) => Self::WaitingForCursorReply(due),
            Self::WaitingForPrompt(_) => Self::Ready,
            Self::Ready | Self::WaitingForCursorReply(_) | Self::WaitingForReplyAck(_) => self,
        }
    }

    const fn after_reply(self) -> Self {
        match self {
            Self::WaitingForCursorReply(due) => Self::WaitingForReplyAck(due),
            Self::Ready | Self::WaitingForPrompt(_) | Self::WaitingForReplyAck(_) => self,
        }
    }

    const fn after_output(self) -> Self {
        match self {
            Self::WaitingForReplyAck(_) => Self::Ready,
            Self::Ready | Self::WaitingForPrompt(_) | Self::WaitingForCursorReply(_) => self,
        }
    }

    fn after_time(self, now: Instant) -> Self {
        match self {
            Self::WaitingForPrompt(due)
            | Self::WaitingForCursorReply(due)
            | Self::WaitingForReplyAck(due)
                if due <= now =>
            {
                Self::Ready
            }
            _ => self,
        }
    }
}

pub struct HiddenFish {
    terminal: PseudoTerminal,
    scanner: Scanner,
    emulator: Emulator,
    files: FishFiles,
    outbox: Outbox,
    prompt: PromptState,
    drawn_prompt: DrawnPrompt,
    size: PaneSize,
    resize_pause: ResizePause,
    is_started: bool,
    names: NamesForFish,
}

impl HiddenFish {
    pub fn start(setup: &FishSetup, send_output: OutputReceiver) -> Result<Self, FishNotStarted> {
        Self::start_with(setup, fish_command(setup), send_output)
    }

    pub fn start_elsewhere(
        setup: &FishSetup,
        history: &str,
        send_output: OutputReceiver,
    ) -> Result<Self, FishNotStarted> {
        let empty_folder = setup.folders.fish_cache().join(EMPTY_FOLDER);
        create_private_folder(&empty_folder)?;
        let mut command = fish_command(setup);
        command.cwd(empty_folder);
        command.env(HISTORY_ELSEWHERE_VARIABLE, history);
        Self::start_with(setup, command, send_output)
    }

    fn start_with(
        setup: &FishSetup,
        command: CommandBuilder,
        send_output: OutputReceiver,
    ) -> Result<Self, FishNotStarted> {
        let files = FishFiles::in_folder(&setup.messages)?;
        fs::create_dir_all(setup.folders.fish_cache().join(GENERATED_COMPLETIONS))?;
        let terminal = PseudoTerminal::start(command, setup.size, send_output)?;
        Ok(Self {
            terminal,
            scanner: Scanner::new(setup.secret.clone()),
            emulator: Emulator::new(EmulatorSetup {
                size: setup.size,
                scrollback_lines: LINES_FOR_LONG_COMMANDS,
                palette: Arc::clone(&setup.palette),
            }),
            files,
            outbox: Outbox::default(),
            prompt: PromptState::default(),
            drawn_prompt: DrawnPrompt::default(),
            size: setup.size,
            resize_pause: ResizePause::default(),
            is_started: false,
            names: NamesForFish::default(),
        })
    }

    pub const fn is_started(&self) -> bool {
        self.is_started
    }

    pub const fn files(&self) -> &FishFiles {
        &self.files
    }

    pub const fn emulator(&self) -> &Emulator {
        &self.emulator
    }

    pub const fn emulator_mut(&mut self) -> &mut Emulator {
        &mut self.emulator
    }

    pub fn press(&mut self, keys: Vec<u8>) {
        self.outbox.add(Delivery::Keys(keys));
        self.send_waiting();
    }

    pub fn resize(&mut self, size: PaneSize) {
        if size == self.size {
            return;
        }
        self.size = size;
        self.terminal.resize(size);
        self.emulator.resize(size);
        if self.is_started {
            self.resize_pause = ResizePause::begin(Instant::now());
            self.outbox.add(Delivery::Message(FishMessage::Sync));
        }
    }

    pub fn split(&mut self, bytes: &[u8]) -> Vec<StreamPiece> {
        self.scanner.split(bytes)
    }

    pub fn take(&mut self, piece: StreamPiece) -> Option<FishRequest> {
        match piece {
            StreamPiece::Screen(bytes) => {
                self.show(&bytes);
                None
            }
            StreamPiece::Standard(_) => None,
            StreamPiece::Message(message) => self.answer(&message),
        }
    }

    fn show(&mut self, bytes: &[u8]) {
        let was_waiting = self.resize_pause.is_waiting();
        self.resize_pause = self.resize_pause.after_output();
        if was_waiting && !self.resize_pause.is_waiting() {
            self.send_waiting();
        }
        let reaction = self.emulator.show(bytes);
        self.follow(&reaction);
    }

    pub fn finish_update(&mut self) {
        let reaction = self.emulator.finish_update();
        self.follow(&reaction);
    }

    fn follow(&mut self, reaction: &Reaction) {
        if !reaction.replies.is_empty() {
            self.terminal.reply(reaction.replies.as_bytes());
            self.resize_pause = self.resize_pause.after_reply();
        }
        let scrolled = i32::try_from(reaction.scrolled_lines).unwrap_or(i32::MAX);
        self.drawn_prompt.move_up(scrolled);
    }

    fn note_prompt_start(&mut self) {
        self.drawn_prompt = DrawnPrompt {
            line: self.emulator.cursor_position().line.0,
            command_start: None,
        };
    }

    fn note_prompt_end(&mut self) {
        let cursor = self.emulator.cursor_position();
        self.drawn_prompt.command_start = Some(LinePosition {
            line: cursor.line.0,
            column: cursor.column.0,
        });
        self.prompt = self.prompt.after_drawing();
        self.resize_pause = self.resize_pause.after_prompt();
        self.send_waiting();
    }

    fn answer(&mut self, message: &Message) -> Option<FishRequest> {
        let mut values = message.values().into_iter();
        match message.kind.as_str() {
            "started" => {
                self.is_started = true;
                self.send_waiting();
                Some(FishRequest::Started)
            }
            "received" => {
                self.note_received(values.next()?.parse().ok()?);
                None
            }
            "prompt_started" => {
                self.note_prompt_start();
                None
            }
            "prompt_ended" => {
                self.note_prompt_end();
                None
            }
            "submit" => values.next().map(FishRequest::Submit),
            "complete" => {
                let cursor = values.next()?.parse().ok()?;
                let text = values.next()?;
                Some(FishRequest::Complete(TypedText { text, cursor }))
            }
            "clear" => Some(FishRequest::ClearScreen),
            "folder" => values
                .next()
                .map(|folder| FishRequest::ChangeFolder(path_from_fish(&folder))),
            _ => None,
        }
    }

    fn note_received(&mut self, number: u64) {
        let answered = self.outbox.note_answer(number);
        let is_prompt = matches!(answered, Some(FishMessage::Prompt { .. }));
        if is_prompt && self.prompt == PromptState::Requested {
            self.prompt = PromptState::Received;
        }
        if answered == Some(FishMessage::ReadNames) {
            self.names.note_read();
            self.send_next_names();
        }
        self.send_waiting();
    }

    pub fn send(&mut self, message: FishMessage) {
        if matches!(message, FishMessage::Prompt { .. }) {
            self.prompt = PromptState::Requested;
        }
        self.outbox.add(Delivery::Message(message));
        self.send_waiting();
    }

    fn send_waiting(&mut self) {
        if !self.is_started || self.resize_pause.is_waiting() {
            return;
        }
        while let Some(item) = self.outbox.take_next(Instant::now()) {
            self.send_item(item);
        }
    }

    fn send_item(&mut self, item: OutgoingItem) {
        match item {
            OutgoingItem::Keys(keys) => self.terminal.type_in(keys),
            OutgoingItem::MessageValues(values) => self.send_message(&values),
            OutgoingItem::ReadMessageAgain => self.terminal.type_in(READ_MESSAGE_KEY),
        }
    }

    fn send_message(&mut self, values: &[String]) {
        if let Err(error) = self.files.write_message(values) {
            self.follow_failed_write(&error);
            return;
        }
        self.terminal.type_in(READ_MESSAGE_KEY);
    }

    fn follow_failed_write(&mut self, error: &io::Error) {
        if self.outbox.note_failed_write(Instant::now()) == AfterFailedWrite::GivesUp {
            log::warn!("a message for the command line could not be written: {error}");
            self.names.note_not_read();
        }
    }

    pub fn repeat_due(&self) -> Option<Instant> {
        [self.outbox.repeat_due(), self.resize_pause.due()]
            .into_iter()
            .flatten()
            .min()
    }

    pub fn repeat_unanswered_message(&mut self, now: Instant) {
        let was_waiting = self.resize_pause.is_waiting();
        self.resize_pause = self.resize_pause.after_time(now);
        if was_waiting && !self.resize_pause.is_waiting() {
            self.send_waiting();
        }
        if let Some(item) = self.outbox.take_due_repeat(now) {
            self.send_item(item);
            self.send_waiting();
        }
    }

    pub fn know(&mut self, names: ShellNames) {
        self.names.want(names);
        self.send_next_names();
    }

    pub fn known_variable(&self, name: &str) -> Option<&String> {
        self.names.variable(name)
    }

    fn send_next_names(&mut self) {
        let Some(script) = self.names.next_script() else {
            return;
        };
        if let Err(error) = self.files.write_names_script(&script) {
            log::warn!("the names of a shell could not be passed on: {error}");
            self.names.note_not_read();
            return;
        }
        self.send(FishMessage::ReadNames);
    }

    pub const fn forget_prompt(&mut self) {
        self.prompt = PromptState::Outdated;
    }

    pub fn has_current_prompt(&self) -> bool {
        self.prompt == PromptState::Drawn
    }

    pub fn is_settled(&self) -> bool {
        self.outbox.is_empty()
    }

    pub fn is_command_line_empty(&mut self) -> bool {
        if !self.has_current_prompt() || !self.is_settled() {
            return false;
        }
        let Some(start) = self.drawn_prompt.command_start else {
            return false;
        };
        let cursor = self.emulator.cursor_position();
        let is_cursor_at_start = cursor.line.0 == start.line && cursor.column.0 == start.column;
        is_cursor_at_start && self.drawn_command().is_empty()
    }

    pub fn snapshot(&mut self) -> CommandLineSnapshot {
        let first_row = self.first_row();
        let cursor = self.emulator.shown_cursor();
        let rows = self.emulator.rows(self.drawn_lines());
        CommandLineSnapshot {
            rows,
            cursor: cursor.map(|cursor| Cursor {
                visible_row: cursor.visible_row.saturating_sub(first_row),
                ..cursor
            }),
            completions: None,
        }
    }

    pub fn first_row(&self) -> usize {
        usize::try_from(self.drawn_prompt.line)
            .unwrap_or_default()
            .min(self.emulator.cursor_row())
    }

    pub fn row_count(&self) -> usize {
        let end = self
            .emulator
            .rows_with_content()
            .max(self.emulator.cursor_row() + 1);
        end - self.first_row()
    }

    fn drawn_lines(&self) -> std::ops::Range<i32> {
        let first = i32::try_from(self.first_row()).unwrap_or_default();
        let count = i32::try_from(self.row_count()).unwrap_or_default();
        first..first + count
    }

    pub fn drawn_command(&mut self) -> DrawnCommand {
        let start = self
            .drawn_prompt
            .command_start
            .and_then(|start| self.command_start(start));
        DrawnCommand {
            rows: self.emulator.rows(self.drawn_lines()),
            start,
        }
    }

    fn command_start(&self, start: LinePosition) -> Option<CommandStart> {
        let row = usize::try_from(start.line).ok()?;
        Some(CommandStart {
            row: row.checked_sub(self.first_row())?,
            column: start.column,
        })
    }
}

impl PromptState {
    const fn after_drawing(self) -> Self {
        match self {
            Self::Received | Self::Drawn => Self::Drawn,
            Self::Outdated | Self::Requested => self,
        }
    }
}

impl DrawnPrompt {
    const fn move_up(&mut self, lines: i32) {
        self.line -= lines;
        if let Some(start) = &mut self.command_start {
            start.line -= lines;
        }
    }
}

fn fish_command(setup: &FishSetup) -> CommandBuilder {
    let script = setup.bundled.shell_scripts().join(SCRIPT_FILE);
    let mut command = CommandBuilder::new(setup.bundled.fish_program());
    command.args([
        "--features=no-query-term",
        "--interactive",
        "--init-command",
    ]);
    command.arg(format!(
        "source {}",
        quoted_for_fish(&path_for_fish(&script))
    ));
    command.cwd(&setup.start_folder);
    describe_terminal(&mut command);
    command.env("HOME", path_for_fish(&setup.home));
    command.env(
        "XDG_CONFIG_HOME",
        path_for_fish(&setup.folders.fish_configuration()),
    );
    command.env("XDG_CACHE_HOME", path_for_fish(&setup.folders.fish_cache()));
    command.env("XDG_DATA_HOME", path_for_fish(&setup.folders.fish_data()));
    command.env(SECRET_VARIABLE, &setup.secret);
    command.env(FOLDER_VARIABLE, path_for_fish(&setup.messages));
    command.env(
        OWN_BINDINGS_VARIABLE,
        path_for_fish(&setup.folders.input_fish_file()),
    );
    if setup.engine_draws_list {
        command.env(DRAWS_LIST_VARIABLE, "yes");
    }
    command
}
