use std::fmt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crossbeam_channel::Sender;
use jiff::civil::Time;

use super::PaneInput;
use super::change_reading::RepositoryChanges;
use super::completing::{AnsweredCompletions, CompletionState};
use super::connections::{Connection, LevelsSetAside};
use super::fish_side::FishRestarts;
use super::remote_shell::ShellElsewhere;
use super::stages::Stage;
use super::typing::CommandBeginning;
use super::windows_names::{NumberedNames, WindowsNamesState};
use crate::command_line::echo::EchoFilter;
use crate::command_line::hidden_fish::HiddenFish;
use crate::command_line::outbox::FishMessage;
use crate::command_line::prompt::PromptUser;
use crate::contract::activity::ExitStatus;
use crate::contract::remote::{ServerName, ShownFolder};
use crate::contract::shells::ShellId;
use crate::project::ProjectFacts;
use crate::shells::adapter::ShellAdapter;
use crate::shells::power_shell::LinkMessage;
use crate::shells::remote::connection::Server;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct LevelNumber(u64);

impl LevelNumber {
    pub const FIRST: Self = Self(1);

    const fn next(self) -> Self {
        Self(self.0 + 1)
    }
}

impl fmt::Display for LevelNumber {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ShellLocation {
    ThisComputer,
    Distribution(String),
    Server(Server),
}

impl ShellLocation {
    pub const fn server(&self) -> Option<&Server> {
        match self {
            Self::Server(server) => Some(server),
            Self::ThisComputer | Self::Distribution(_) => None,
        }
    }

    pub fn server_name(&self) -> Option<ServerName> {
        self.server().map(|server| server.name.clone())
    }

    pub fn of(shell: &ShellId) -> Self {
        match shell {
            ShellId::Wsl(distribution) => Self::Distribution(distribution.clone()),
            _ => Self::ThisComputer,
        }
    }
}

#[derive(Clone, Debug)]
pub struct LevelIdentity {
    pub number: LevelNumber,
    pub location: ShellLocation,
    pub user: PromptUser,
    pub is_switched_user: bool,
    pub secret: String,
    pub messages: PathBuf,
}

#[derive(Clone, Debug, Default)]
pub struct ShellFacts {
    pub folder: PathBuf,
    pub home: PathBuf,
    pub shown_folder: Option<ShownFolder>,
    pub place: ProjectFacts,
    pub changes: Option<RepositoryChanges>,
    pub shell_prompt: String,
    pub last_status: Option<ExitStatus>,
    pub last_duration: Option<Duration>,
    pub prompt_appeared: Option<Time>,
}

impl ShellFacts {
    pub fn expected_place(&self, home: &Path) -> ProjectFacts {
        self.place.expected_in(&self.folder, home)
    }
}

#[derive(Clone, Debug)]
pub struct LevelAnswer {
    pub level: LevelNumber,
    pub answer: Answer,
}

#[derive(Clone, Debug)]
pub enum Answer {
    Link(LinkMessage),
    Names(NumberedNames),
    ModuleCommands(Vec<String>),
    Completions(AnsweredCompletions),
}

#[derive(Clone)]
pub struct AnswerSender {
    pub level: LevelNumber,
    pub inputs: Sender<PaneInput>,
}

impl AnswerSender {
    pub fn send(&self, answer: Answer) {
        let _ = self.inputs.send(PaneInput::Answer(LevelAnswer {
            level: self.level,
            answer,
        }));
    }
}

#[derive(Clone, Debug, Default)]
pub struct ReportedCommand {
    text: Option<String>,
    has_prompt_appeared_since: bool,
}

impl ReportedCommand {
    pub const fn new(text: Option<String>) -> Self {
        Self {
            text,
            has_prompt_appeared_since: false,
        }
    }

    pub const fn note_prompt(&mut self) {
        self.has_prompt_appeared_since = true;
    }

    pub fn note_started_command(&mut self) {
        if self.has_prompt_appeared_since {
            *self = Self::default();
        }
    }
}

pub struct LevelSetup {
    pub identity: LevelIdentity,
    pub folder: PathBuf,
    pub adapter: Box<dyn ShellAdapter>,
    pub completing: CompletionState,
    pub inputs: Sender<PaneInput>,
}

pub struct ShellLevel {
    pub identity: LevelIdentity,
    pub adapter: Box<dyn ShellAdapter>,
    pub echo: EchoFilter,
    pub started: Instant,
    pub start_folder: PathBuf,
    pub stage: Stage,
    pub reported_command: ReportedCommand,
    pub facts: ShellFacts,
    pub has_become_plain: bool,
    pub elsewhere: Option<ShellElsewhere>,
    pub connection: Option<Connection>,
    pub set_aside: Option<LevelsSetAside>,
    pub fish: Option<HiddenFish>,
    pub fish_restarts: FishRestarts,
    pub completing: CompletionState,
    pub windows_names: WindowsNamesState,
    pub command_beginning: CommandBeginning,
    pub answers: AnswerSender,
}

impl ShellLevel {
    pub fn new(setup: LevelSetup) -> Self {
        Self {
            answers: AnswerSender {
                level: setup.identity.number,
                inputs: setup.inputs,
            },
            identity: setup.identity,
            echo: EchoFilter::new(setup.adapter.echo_end()),
            adapter: setup.adapter,
            started: Instant::now(),
            start_folder: setup.folder.clone(),
            stage: Stage::Starting,
            reported_command: ReportedCommand::default(),
            facts: ShellFacts {
                folder: setup.folder,
                ..ShellFacts::default()
            },
            has_become_plain: false,
            elsewhere: None,
            connection: None,
            set_aside: None,
            fish: None,
            fish_restarts: FishRestarts::default(),
            completing: setup.completing,
            windows_names: WindowsNamesState::default(),
            command_beginning: CommandBeginning::now(),
        }
    }

    pub fn use_adapter(&mut self, adapter: Box<dyn ShellAdapter>) {
        self.echo = EchoFilter::new(adapter.echo_end());
        self.adapter = adapter;
    }

    pub fn start_again_with(&mut self, adapter: Box<dyn ShellAdapter>) {
        self.use_adapter(adapter);
        self.started = Instant::now();
        self.stage = self.first_stage();
        self.reported_command = ReportedCommand::default();
    }

    pub fn typed_command(&self) -> Option<&str> {
        let reported = self
            .reported_command
            .text
            .as_deref()
            .filter(|_| self.stage.is_running());
        self.stage.submitted_text().or(reported)
    }

    const fn first_stage(&self) -> Stage {
        if self.fish.is_none() {
            return Stage::Typing;
        }
        Stage::Starting
    }

    pub const fn has_been_ready(&self) -> bool {
        !matches!(self.stage, Stage::Starting)
    }

    pub const fn use_new_number(&mut self, number: LevelNumber) {
        self.identity.number = number;
        self.answers.level = number;
    }

    pub fn lies_above_another_shell(&self) -> bool {
        self.identity.number != LevelNumber::FIRST
    }

    pub fn has_files_elsewhere(&self) -> bool {
        self.identity.location != ShellLocation::ThisComputer
    }

    pub fn is_asked_through_the_terminal(&self) -> bool {
        self.has_files_elsewhere() || self.identity.is_switched_user
    }

    pub fn questions_answered_from(&self) -> Option<Instant> {
        self.elsewhere
            .as_ref()
            .map_or(Some(self.started), ShellElsewhere::hooks_arrived)
    }

    pub fn tell_fish(&mut self, message: FishMessage) {
        if let Some(fish) = &mut self.fish {
            fish.send(message);
        }
    }

    pub fn take_answer(&mut self, answer: Answer) {
        match answer {
            Answer::Link(LinkMessage::Unfinished) => {}
            Answer::Link(LinkMessage::Names(names)) => self.know_windows_names(names),
            Answer::Link(LinkMessage::Completions(answer)) => {
                self.take_power_shell_completions(answer);
            }
            Answer::Names(names) => self.know_latest_names(names),
            Answer::ModuleCommands(commands) => self.know_module_commands(commands),
            Answer::Completions(answer) => self.take_completions(answer),
        }
    }

    pub const fn is_fish_waiting(&self) -> bool {
        self.fish.is_some() && matches!(self.stage, Stage::Typing)
    }

    pub fn is_fish_showing_prompt(&self) -> bool {
        let is_ready = |fish: &HiddenFish| fish.has_current_prompt() && fish.is_settled();
        matches!(self.stage, Stage::Typing) && self.fish.as_ref().is_some_and(is_ready)
    }
}

pub struct ShellLevels {
    first: ShellLevel,
    above: Vec<ShellLevel>,
    last_number: LevelNumber,
}

impl ShellLevels {
    pub const fn new(first: ShellLevel) -> Self {
        Self {
            last_number: first.identity.number,
            first,
            above: Vec::new(),
        }
    }

    pub const fn first(&self) -> &ShellLevel {
        &self.first
    }

    pub fn current(&self) -> &ShellLevel {
        self.above.last().unwrap_or(&self.first)
    }

    pub fn current_mut(&mut self) -> &mut ShellLevel {
        self.above.last_mut().unwrap_or(&mut self.first)
    }

    pub fn shown(&self) -> &ShellLevel {
        let from_the_top = self.above.iter().rev();
        from_the_top
            .into_iter()
            .find(|level| level.has_been_ready())
            .unwrap_or(&self.first)
    }

    pub fn is_shown_shell_reached_with_one_login(&self) -> bool {
        let shown = self.shown().identity.number;
        let mut above_the_login = self.above.iter().skip(1);
        above_the_login
            .all(|level| level.identity.is_switched_user || level.identity.number > shown)
    }

    pub fn number_below_current(&self) -> LevelNumber {
        let below = self.above.iter().rev().nth(1);
        below.unwrap_or(&self.first).identity.number
    }

    pub fn only_current_reads_encoded_commands(&self) -> bool {
        let mut readers = self
            .all()
            .filter(|level| level.adapter.exchanges_encoded_commands());
        let lowest_reader = readers.next();
        lowest_reader.is_some_and(|level| self.is_current(level.identity.number))
    }

    pub fn is_current(&self, number: LevelNumber) -> bool {
        self.current().identity.number == number
    }

    pub fn all(&self) -> impl Iterator<Item = &ShellLevel> {
        std::iter::once(&self.first).chain(&self.above)
    }

    pub fn all_mut(&mut self) -> impl Iterator<Item = &mut ShellLevel> {
        std::iter::once(&mut self.first).chain(&mut self.above)
    }

    pub fn numbered(&mut self, number: LevelNumber) -> Option<&mut ShellLevel> {
        self.all_mut().find(|level| level.identity.number == number)
    }

    pub fn fishes_mut(&mut self) -> impl Iterator<Item = &mut HiddenFish> {
        self.all_mut().filter_map(|level| level.fish.as_mut())
    }

    pub fn stop_fishes(&mut self) {
        for level in self.all_mut() {
            level.fish = None;
        }
    }

    pub fn take_answer(&mut self, answer: LevelAnswer) {
        if let Some(level) = self.numbered(answer.level) {
            level.take_answer(answer.answer);
        }
    }

    pub fn number_of_secret(&self, secret: &str) -> Option<LevelNumber> {
        self.all()
            .find(|level| level.identity.secret == secret)
            .map(|level| level.identity.number)
    }

    pub const fn next_number(&mut self) -> LevelNumber {
        self.last_number = self.last_number.next();
        self.last_number
    }

    pub fn add(&mut self, level: ShellLevel) {
        self.above.push(level);
    }

    pub fn go_back_to(&mut self, number: LevelNumber) -> Vec<ShellLevel> {
        let position = self.all().position(|level| level.identity.number == number);
        position
            .map(|levels_kept_above| self.above.split_off(levels_kept_above))
            .unwrap_or_default()
    }
}
