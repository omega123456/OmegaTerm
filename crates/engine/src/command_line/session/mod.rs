mod background_reading;
mod change_reading;
mod completing;
mod connections;
mod drawing;
mod early_text;
mod events;
mod facts;
mod fish_side;
pub mod levels;
mod login_notices;
mod pointing;
pub mod project_commands;
mod project_reading;
mod remote_shell;
pub mod search_path;
mod servers;
mod shell_side;
mod stages;
mod typing;
mod windows_names;

use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use crossbeam_channel::{Receiver, RecvError, Sender, never, select_biased};

use self::change_reading::{ChangeReader, start_change_reader};
pub use self::completing::{AnsweredCompletions, CompletionState};
use self::drawing::PaneView;
use self::events::PaneEvents;
use self::facts::KnownFacts;
pub use self::facts::PaneWatchFacts;
use self::levels::{Answer, LevelAnswer, LevelNumber, ShellLevels};
pub use self::project_commands::{PaneProjectContext, StrictFirstCommand};
use self::project_reading::{ProjectReader, start_project_reader};
pub use self::remote_shell::Patience;
use self::search_path::SearchPath;
use self::shell_side::ShellSide;
use self::typing::HeldInput;
use super::outbox::FishMessage;
use crate::contract::activity::ExitStatus;
use crate::contract::colours::ColourPalette;
use crate::contract::events::EventReceiver;
use crate::contract::input::KeyboardLayout;
use crate::contract::problems::Problem;
use crate::contract::project_commands::InsertProjectCommand;
use crate::contract::prompt::{PromptPart, PromptSettings};
use crate::contract::remote::{LoginNotice, RepeatableLogin};
use crate::contract::requests::PaneRequest;
use crate::contract::settings::{OptionKey, Settings};
use crate::contract::shells::{CommandLineKind, PaneLaunch, ShellDescription};
use crate::contract::snapshot::PaneSize;
use crate::folders::{BundledFolders, PersonalFolders};
use crate::shells::power_shell::LinkMessage;
use crate::shells::remote::questions::ShellChoices;
use crate::terminal::drawing_clock::DrawingClock;
use crate::terminal::emulator::Reaction;
use crate::terminal::live_text::LiveText;
use crate::terminal::pseudo_terminal::TerminalOutput;

#[derive(Clone, Debug)]
pub struct SessionOptions {
    pub scrollback_lines: usize,
    pub option_key: OptionKey,
    pub keyboard_layout: Option<KeyboardLayout>,
    pub choices: ShellChoices,
    pub prompt: PromptSettings,
    pub patience: Patience,
}

impl SessionOptions {
    pub fn new(settings: &Settings, keyboard_layout: Option<KeyboardLayout>) -> Self {
        Self {
            scrollback_lines: settings.terminal.scrollback_lines,
            option_key: settings.terminal.option_key,
            keyboard_layout,
            choices: ShellChoices {
                shows_shell_prompt: settings.general.shell_prompt,
                runs_ssh_plainly: !settings.general.ssh_command_line,
                runs_sudo_plainly: !settings.general.sudo_command_line,
            },
            prompt: settings.prompt.clone(),
            patience: Patience::default(),
        }
    }
}

impl SessionOptions {
    pub fn shows_git_changes(&self) -> bool {
        !self.choices.shows_shell_prompt && self.prompt.shows(PromptPart::Changes)
    }
}

#[derive(Clone)]
pub struct SessionPlaces {
    pub folders: PersonalFolders,
    pub bundled: BundledFolders,
    pub home: PathBuf,
}

#[derive(Clone)]
pub struct SessionLinks {
    pub send_event: EventReceiver,
    pub inputs: Sender<PaneInput>,
    pub outputs: Sender<PaneOutput>,
}

pub struct SessionSetup {
    pub launch: PaneLaunch,
    pub shell: ShellDescription,
    pub size: PaneSize,
    pub palette: Arc<ColourPalette>,
    pub options: SessionOptions,
    pub places: SessionPlaces,
    pub links: SessionLinks,
    pub strict_first_command: Option<StrictFirstCommand>,
    pub repeated_login: Option<RepeatableLogin>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OutputSource {
    Shell,
    Fish(LevelNumber),
}

#[derive(Clone, Debug)]
pub struct PaneOutput {
    pub source: OutputSource,
    pub output: TerminalOutput,
}

#[derive(Clone, Debug)]
pub enum PaneInput {
    Request(PaneRequest),
    UseOptions(SessionOptions),
    Answer(LevelAnswer),
    MergeHistory,
    ReportFacts(Sender<PaneWatchFacts>),
    ReportSearchPath(Sender<SearchPath>),
    ReportProjectCommandsContext(Sender<PaneProjectContext>),
    InsertProjectCommand(InsertProjectCommand),
    Close,
}

pub struct PaneSession {
    setup: SessionSetup,
    events: PaneEvents,
    levels: ShellLevels,
    shell: ShellSide,
    view: PaneView,
    facts: KnownFacts,
    live_text: LiveText,
    projects: ProjectReader,
    changes: ChangeReader,
    held_input: Vec<HeldInput>,
    strict_first_command: Option<StrictFirstCommand>,
    repeated_login: Option<RepeatableLogin>,
    login_notice: Option<LoginNotice>,
    expects_submission: bool,
    is_closed: bool,
}

impl PaneSession {
    pub fn start(setup: SessionSetup) -> io::Result<Self> {
        let pane = setup.launch.pane;
        let folders = &setup.places.folders;
        let _ = folders.remove_pane_messages(pane);
        let messages = folders.create_pane_messages(pane)?;
        let events = PaneEvents::new(pane, Arc::clone(&setup.links.send_event));
        let projects = start_project_reader(setup.places.home.clone())?;
        let strict_first_command = setup.strict_first_command.clone();
        let repeated_login = setup.repeated_login.clone();
        let mut session = Self {
            levels: ShellLevels::new(setup.first_level(&messages)?),
            shell: ShellSide::new(&setup),
            view: PaneView::default(),
            facts: KnownFacts::default(),
            live_text: LiveText::default(),
            setup,
            events,
            projects,
            changes: start_change_reader()?,
            held_input: Vec::new(),
            strict_first_command,
            repeated_login,
            login_notice: None,
            expects_submission: false,
            is_closed: false,
        };
        session.check_strict_first_command_at_start();
        session.ask_for_project_at_start();
        if session.has_hidden_fish() {
            session.start_fish(LevelNumber::FIRST);
        }
        session.start_shell();
        Ok(session)
    }

    pub(super) fn has_hidden_fish(&self) -> bool {
        self.setup.shell.id.command_line() == CommandLineKind::HiddenFish
    }

    fn report_not_started(&self, reason: String) {
        self.events.report_problem(Problem::ShellNotStarted {
            pane: self.setup.launch.pane,
            reason,
        });
    }

    pub fn run(mut self, inputs: &Receiver<PaneInput>, outputs: Receiver<PaneOutput>) {
        let mut clock = DrawingClock::start();
        let clock_rings = clock.rings();
        let read_projects = self.projects.answers();
        let read_changes = self.changes.answers();
        while !self.is_closed {
            clock.ring_at(self.view.drawing_due());
            let deadline = self
                .next_deadline()
                .map_or_else(never, crossbeam_channel::at);
            select_biased! {
                recv(inputs) -> input => self.take_input(input.unwrap_or(PaneInput::Close)),
                recv(clock_rings) -> _ => clock.note_ring(),
                recv(deadline) -> _ => {}
                recv(read_projects) -> read => self.take_read_project(read),
                recv(read_changes) -> read => self.take_read_changes(read),
                recv(outputs) -> output => self.take_output(output),
            }
            self.act_on_time(Instant::now());
        }
        let_programs_write_without_waiting(outputs);
        self.stop_programs();
        self.events.closed();
    }

    fn take_input(&mut self, input: PaneInput) {
        match input {
            PaneInput::Request(request) => self.take_request(request),
            PaneInput::UseOptions(options) => self.use_options(options),
            PaneInput::Answer(answer) => self.take_answer(answer),
            PaneInput::MergeHistory => self.merge_history(),
            PaneInput::ReportFacts(receiver) => {
                let _ = receiver.send(self.pane_facts());
            }
            PaneInput::ReportSearchPath(receiver) => {
                let _ = receiver.send(self.search_path());
            }
            PaneInput::ReportProjectCommandsContext(receiver) => {
                let _ = receiver.send(self.project_commands_context());
            }
            PaneInput::InsertProjectCommand(request) => self.insert_project_command(request),
            PaneInput::Close => self.is_closed = true,
        }
    }

    fn take_request(&mut self, request: PaneRequest) {
        match request {
            PaneRequest::PressKey(press) => self.press_key(press),
            PaneRequest::TypeText(text) => self.type_text(text),
            PaneRequest::Paste(paste) => self.paste(&paste),
            PaneRequest::UseMouse(input) => self.use_mouse(input),
            PaneRequest::TurnWheel(turn) => self.turn_wheel(turn),
            PaneRequest::ChangeFocus { is_focused } => self.change_focus(is_focused),
            PaneRequest::Resize(size) => self.resize(size),
            PaneRequest::Scroll(scroll) => self.scroll(scroll),
            PaneRequest::Search(search) => self.search(search),
            PaneRequest::Select(selection) => self.select(selection),
            PaneRequest::CopySelection => self.copy_selection(),
            PaneRequest::ChooseCompletion(position) => self.choose_completion(position),
            PaneRequest::FindLink(point) => self.find_link(point),
            PaneRequest::UseColours(palette) => self.use_palette(&palette),
        }
    }

    fn take_output(&mut self, output: Result<PaneOutput, RecvError>) {
        let Ok(output) = output else { return };
        match (output.source, output.output) {
            (OutputSource::Shell, TerminalOutput::Bytes(bytes)) => self.take_shell_output(&bytes),
            (OutputSource::Shell, TerminalOutput::Ended(end)) => self.shell_ended(&end),
            (OutputSource::Fish(level), TerminalOutput::Bytes(bytes)) => {
                self.take_fish_output(level, &bytes);
            }
            (OutputSource::Fish(level), TerminalOutput::Ended(end)) => {
                self.fish_ended(level, end.exit_status);
            }
        }
    }

    fn take_answer(&mut self, answer: LevelAnswer) {
        let is_current = self.levels.is_current(answer.level);
        let is_unfinished = matches!(answer.answer, Answer::Link(LinkMessage::Unfinished));
        if is_unfinished && is_current {
            self.power_shell_is_unfinished();
            return;
        }
        self.levels.take_answer(answer);
        if is_current {
            self.note_change();
        }
    }

    fn merge_history(&mut self) {
        for level in self.levels.all_mut() {
            level.tell_fish(FishMessage::MergeHistory);
        }
    }

    fn use_options(&mut self, options: SessionOptions) {
        let has_new_scrollback = options.scrollback_lines != self.setup.options.scrollback_lines;
        if has_new_scrollback {
            self.shell
                .emulator
                .keep_scrollback_lines(options.scrollback_lines);
            let history_lines = self.shell.emulator.history_lines();
            self.view.note_output(&Reaction::default(), history_lines);
        }
        let showed_git_changes = self.setup.options.shows_git_changes();
        self.setup.options = options;
        self.pass_on_choices();
        if !showed_git_changes {
            self.ask_for_changes();
        }
        self.go_on_asking();
        self.report_place();
        self.redraw_prompt();
        self.note_change();
    }

    fn use_palette(&mut self, palette: &Arc<ColourPalette>) {
        self.setup.palette = Arc::clone(palette);
        self.shell.emulator.use_palette(Arc::clone(palette));
        for fish in self.levels.fishes_mut() {
            fish.emulator_mut().use_palette(Arc::clone(palette));
        }
        self.note_change();
    }

    fn resize(&mut self, size: PaneSize) {
        let size = PaneSize {
            columns: size.columns.max(1),
            rows: size.rows.max(1),
        };
        self.setup.size = size;
        self.shell.resize(size);
        for fish in self.levels.fishes_mut() {
            fish.resize(size);
        }
        self.view.note_new_size();
        self.redraw_prompt();
        self.note_change();
    }

    fn next_deadline(&self) -> Option<Instant> {
        let level = self.levels.current();
        [
            self.view.next_search(),
            self.shell.emulator.unfinished_update_ends(),
            level.echo.release_due(),
            level.attention_ends(),
            self.fish_update_ends(),
            self.fish_repeat_due(),
            self.answer_due(),
            self.cancel_again_due(),
            level.command_beginning.interrupt_due(),
            self.facts.next_program_check(),
            self.plain_first_command_due(),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    fn act_on_time(&mut self, now: Instant) {
        if self.levels.current().echo.is_release_due(now) {
            self.begin_running();
        }
        self.go_on_without_answer(now);
        self.finish_late_updates(now);
        self.repeat_unanswered_messages(now);
        self.answer_starting_shell(now);
        self.cancel_again_when_ignored(now);
        self.send_early_interrupt(now);
        self.check_programs(now);
        self.write_plain_first_command_when_due(now);
        self.search_again_when_due(now);
        self.draw_when_due(now);
    }

    fn end_session(&mut self, status: ExitStatus) {
        self.report_activity();
        log::info!("a shell ended with status {}", status.0);
        self.is_closed = true;
    }

    fn stop_programs(&mut self) {
        self.stop_shell();
        self.levels.stop_fishes();
        let _ = self
            .setup
            .places
            .folders
            .remove_pane_messages(self.setup.launch.pane);
    }
}

fn let_programs_write_without_waiting(outputs: Receiver<PaneOutput>) {
    drop(outputs);
}
