use std::collections::VecDeque;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use portable_pty::CommandBuilder;
use thiserror::Error;

use super::completions::TypedText;
use super::fish_files::FishFiles;
use super::painted_command::{CommandStart, DrawnCommand};
use crate::contract::colours::ColourPalette;
use crate::contract::snapshot::{CommandLineSnapshot, Cursor, PaneSize};
use crate::folders::{BundledFolders, PersonalFolders};
use crate::shells::environment::{FOLDER_VARIABLE, SECRET_VARIABLE, describe_terminal};
use crate::shells::names::{ShellNames, quoted_for_fish};
use crate::shells::posix_paths::{path_for_fish, path_from_fish};
use crate::terminal::emulator::{Emulator, EmulatorSetup, Reaction};
use crate::terminal::messages::{Message, Scanner, StandardMessage, StreamPiece};
use crate::terminal::pseudo_terminal::{NotStarted, OutputReceiver, PseudoTerminal};

const READ_MESSAGE_KEY: &[u8] = b"\x1b[24;8~";
const SCRIPT_FILE: &str = "input-box.fish";
const GENERATED_COMPLETIONS: &str = "fish/generated_completions";
const DRAWS_LIST_VARIABLE: &str = "OMEGATERM_DRAWS_LIST";
const OWN_BINDINGS_VARIABLE: &str = "OMEGATERM_INPUT_FISH";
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

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FishMessage {
    Prompt { folder: PathBuf, prompt: String },
    Edit(TypedText),
    Insert(String),
    Remember(String),
    ReadNames,
    MergeHistory,
}

impl FishMessage {
    fn values(self) -> Vec<String> {
        match self {
            Self::Prompt { folder, prompt } => {
                vec!["prompt".into(), path_for_fish(&folder), prompt]
            }
            Self::Edit(typed) => vec!["edit".into(), typed.text, typed.cursor.to_string()],
            Self::Insert(text) => vec!["insert".into(), text],
            Self::Remember(command) => vec!["remember".into(), command],
            Self::ReadNames => vec!["names".into()],
            Self::MergeHistory => vec!["merge".into()],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum PromptState {
    #[default]
    Outdated,
    Requested,
    Received,
    Drawn,
}

#[derive(Default)]
struct Outbox {
    waiting: VecDeque<FishMessage>,
    unanswered: Option<FishMessage>,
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

pub struct HiddenFish {
    terminal: PseudoTerminal,
    scanner: Scanner,
    emulator: Emulator,
    files: FishFiles,
    outbox: Outbox,
    prompt: PromptState,
    drawn_prompt: DrawnPrompt,
    is_started: bool,
    names: ShellNames,
}

impl HiddenFish {
    pub fn start(setup: &FishSetup, send_output: OutputReceiver) -> Result<Self, FishNotStarted> {
        let files = FishFiles::in_folder(&setup.messages)?;
        fs::create_dir_all(setup.folders.fish_cache().join(GENERATED_COMPLETIONS))?;
        let terminal = PseudoTerminal::start(fish_command(setup), setup.size, send_output)?;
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
            is_started: false,
            names: ShellNames::default(),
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

    pub fn press(&self, keys: Vec<u8>) {
        self.terminal.write(keys);
    }

    pub fn resize(&mut self, size: PaneSize) {
        self.terminal.resize(size);
        self.emulator.resize(size);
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
            StreamPiece::Standard(message) => {
                self.note_prompt(&message);
                None
            }
            StreamPiece::Message(message) => self.answer(&message),
        }
    }

    fn show(&mut self, bytes: &[u8]) {
        let reaction = self.emulator.show(bytes);
        self.follow(&reaction);
    }

    pub fn finish_update(&mut self) {
        let reaction = self.emulator.finish_update();
        self.follow(&reaction);
    }

    fn follow(&mut self, reaction: &Reaction) {
        if !reaction.replies.is_empty() {
            self.terminal.write(reaction.replies.as_bytes());
        }
        let scrolled = i32::try_from(reaction.scrolled_lines).unwrap_or(i32::MAX);
        self.drawn_prompt.move_up(scrolled);
    }

    fn note_prompt(&mut self, message: &StandardMessage) {
        let cursor = self.emulator.cursor_position();
        match message {
            StandardMessage::PromptStarted => {
                self.drawn_prompt = DrawnPrompt {
                    line: cursor.line.0,
                    command_start: None,
                };
            }
            StandardMessage::PromptEnded => {
                self.drawn_prompt.command_start = Some(LinePosition {
                    line: cursor.line.0,
                    column: cursor.column.0,
                });
                self.prompt = self.prompt.after_drawing();
            }
            _ => {}
        }
    }

    fn answer(&mut self, message: &Message) -> Option<FishRequest> {
        let mut values = message.values().into_iter();
        match message.kind.as_str() {
            "started" => {
                self.is_started = true;
                self.send_next();
                Some(FishRequest::Started)
            }
            "received" => {
                self.note_received();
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

    fn note_received(&mut self) {
        let answered = self.outbox.unanswered.take();
        let is_prompt = matches!(answered, Some(FishMessage::Prompt { .. }));
        if is_prompt && self.prompt == PromptState::Requested {
            self.prompt = PromptState::Received;
        }
        self.send_next();
    }

    pub fn send(&mut self, message: FishMessage) {
        if matches!(message, FishMessage::Prompt { .. }) {
            self.prompt = PromptState::Requested;
        }
        self.outbox.waiting.push_back(message);
        self.send_next();
    }

    fn send_next(&mut self) {
        let is_busy = self.outbox.unanswered.is_some() || !self.is_started;
        if is_busy {
            return;
        }
        let Some(message) = self.outbox.waiting.pop_front() else {
            return;
        };
        if let Err(error) = self.files.write_message(&message.clone().values()) {
            log::warn!("a message for the command line could not be written: {error}");
            return;
        }
        self.outbox.unanswered = Some(message);
        self.terminal.write(READ_MESSAGE_KEY);
    }

    pub fn know(&mut self, names: ShellNames) {
        let script = names.fish_script_after(&self.names);
        if script.is_empty() {
            return;
        }
        if let Err(error) = self.files.write_names_script(&script) {
            log::warn!("the names of a shell could not be passed on: {error}");
            return;
        }
        self.names = names;
        self.send(FishMessage::ReadNames);
    }

    pub const fn forget_prompt(&mut self) {
        self.prompt = PromptState::Outdated;
    }

    pub fn has_current_prompt(&self) -> bool {
        self.prompt == PromptState::Drawn
    }

    pub fn is_settled(&self) -> bool {
        self.outbox.unanswered.is_none() && self.outbox.waiting.is_empty()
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
