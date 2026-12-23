mod completing;
mod drawing;
mod events;
mod facts;
mod fish_side;
mod pointing;
mod project_reading;
mod shell_side;
mod stages;
mod typing;
mod windows_names;

use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use crossbeam_channel::{Receiver, RecvError, Sender, never, select_biased};

use self::completing::CompletionState;
use self::drawing::PaneView;
use self::events::PaneEvents;
use self::facts::KnownFacts;
use self::fish_side::FishRestarts;
use self::project_reading::ProjectReader;
use self::shell_side::ShellSide;
use self::stages::Stage;
use self::typing::{CommandBeginning, HeldInput};
use self::windows_names::{NumberedNames, WindowsNamesState};
use super::completions::FoundCompletions;
use super::hidden_fish::HiddenFish;
use super::outbox::FishMessage;
use crate::contract::activity::ExitStatus;
use crate::contract::agents::PaneFacts;
use crate::contract::colours::ColourPalette;
use crate::contract::events::EventReceiver;
use crate::contract::input::KeyboardLayout;
use crate::contract::problems::Problem;
use crate::contract::requests::PaneRequest;
use crate::contract::settings::{OptionKey, Settings};
use crate::contract::shells::{CommandLineKind, PaneLaunch, ShellDescription};
use crate::contract::snapshot::PaneSize;
use crate::folders::{BundledFolders, PersonalFolders};
use crate::shells::power_shell::LinkMessage;
use crate::shells::secret::new_secret;
use crate::terminal::drawing_clock::DrawingClock;
use crate::terminal::pseudo_terminal::TerminalOutput;

#[derive(Clone, Debug)]
pub struct SessionOptions {
    pub scrollback_lines: usize,
    pub option_key: OptionKey,
    pub keyboard_layout: Option<KeyboardLayout>,
    pub shows_shell_prompt: bool,
}

impl SessionOptions {
    pub fn new(settings: &Settings, keyboard_layout: Option<KeyboardLayout>) -> Self {
        Self {
            scrollback_lines: settings.terminal.scrollback_lines,
            option_key: settings.terminal.option_key,
            keyboard_layout,
            shows_shell_prompt: settings.general.shell_prompt,
        }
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
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OutputSource {
    Shell,
    Fish,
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
    Link(LinkMessage),
    KnowNames(NumberedNames),
    ModuleCommands(Vec<String>),
    Completions(AnsweredCompletions),
    MergeHistory,
    ReportFacts(Sender<PaneFacts>),
    Close,
}

#[derive(Clone, Debug)]
pub struct AnsweredCompletions {
    pub number: u64,
    pub found: Option<FoundCompletions>,
}

pub struct PaneSession {
    setup: SessionSetup,
    messages: PathBuf,
    secret: String,
    events: PaneEvents,
    shell: ShellSide,
    fish: Option<HiddenFish>,
    fish_restarts: FishRestarts,
    stage: Stage,
    view: PaneView,
    facts: KnownFacts,
    projects: ProjectReader,
    completing: CompletionState,
    windows_names: WindowsNamesState,
    held_input: Vec<HeldInput>,
    command_beginning: CommandBeginning,
    is_closed: bool,
}

impl PaneSession {
    pub fn start(setup: SessionSetup) -> io::Result<Self> {
        let pane = setup.launch.pane;
        let folders = &setup.places.folders;
        let _ = folders.remove_pane_messages(pane);
        let messages = folders.create_pane_messages(pane)?;
        let secret = new_secret().map_err(io::Error::other)?;
        let events = PaneEvents::new(pane, Arc::clone(&setup.links.send_event));
        let projects = ProjectReader::start(setup.places.home.clone())?;
        let facts = KnownFacts::in_folder(setup.launch.folder.clone());
        let mut session = Self {
            shell: ShellSide::new(&setup),
            view: PaneView::default(),
            completing: CompletionState::new(&setup.places.bundled),
            windows_names: WindowsNamesState::default(),
            setup,
            messages,
            secret,
            events,
            fish: None,
            fish_restarts: FishRestarts::default(),
            stage: Stage::Starting,
            facts,
            projects,
            held_input: Vec::new(),
            command_beginning: CommandBeginning::now(),
            is_closed: false,
        };
        session.ask_for_project_at_start();
        if session.has_hidden_fish() {
            session.start_fish();
        }
        session.start_shell();
        Ok(session)
    }

    fn has_hidden_fish(&self) -> bool {
        self.setup.shell.id.command_line() == CommandLineKind::HiddenFish
    }

    fn report_not_started(&self, reason: String) {
        self.events.report_problem(Problem::ShellNotStarted {
            pane: self.setup.launch.pane,
            reason,
        });
    }

    pub fn run(mut self, inputs: &Receiver<PaneInput>, outputs: &Receiver<PaneOutput>) {
        let mut clock = DrawingClock::start();
        let clock_rings = clock.rings();
        let read_projects = self.projects.answers();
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
                recv(outputs) -> output => self.take_output(output),
            }
            self.act_on_time(Instant::now());
        }
    }

    fn take_input(&mut self, input: PaneInput) {
        match input {
            PaneInput::Request(request) => self.take_request(request),
            PaneInput::UseOptions(options) => self.use_options(options),
            PaneInput::Link(message) => self.take_link_message(message),
            PaneInput::KnowNames(names) => self.know_latest_names(names),
            PaneInput::ModuleCommands(commands) => self.know_module_commands(commands),
            PaneInput::Completions(answer) => self.take_completions(answer),
            PaneInput::MergeHistory => self.tell_fish(FishMessage::MergeHistory),
            PaneInput::ReportFacts(receiver) => {
                let _ = receiver.send(self.pane_facts());
            }
            PaneInput::Close => self.close(),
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
            (OutputSource::Fish, TerminalOutput::Bytes(bytes)) => self.take_fish_output(&bytes),
            (OutputSource::Fish, TerminalOutput::Ended(end)) => self.fish_ended(end.exit_status),
        }
    }

    fn use_options(&mut self, options: SessionOptions) {
        let has_new_scrollback = options.scrollback_lines != self.setup.options.scrollback_lines;
        if has_new_scrollback {
            self.shell
                .emulator
                .keep_scrollback_lines(options.scrollback_lines);
        }
        self.setup.options = options;
        self.ask_for_shell_prompt();
        self.note_change();
    }

    fn use_palette(&mut self, palette: &Arc<ColourPalette>) {
        self.setup.palette = Arc::clone(palette);
        self.shell.emulator.use_palette(Arc::clone(palette));
        if let Some(fish) = &mut self.fish {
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
        if let Some(fish) = &mut self.fish {
            fish.resize(size);
        }
        self.view.note_new_size();
        self.note_change();
    }

    fn next_deadline(&self) -> Option<Instant> {
        [
            self.view.next_search(),
            self.shell.due(),
            self.fish_update_ends(),
            self.fish_repeat_due(),
            self.answer_due(),
            self.cancel_again_due(),
            self.command_beginning.interrupt_due(),
            self.facts.next_program_check(),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    fn act_on_time(&mut self, now: Instant) {
        if self.shell.is_echo_over(now) {
            self.begin_running();
        }
        self.finish_late_updates(now);
        self.repeat_unanswered_message(now);
        self.answer_starting_shell(now);
        self.cancel_again_when_ignored(now);
        self.send_early_interrupt(now);
        self.check_programs(now);
        self.search_again_when_due(now);
        self.draw_when_due(now);
    }

    fn close(&mut self) {
        self.end_session(None);
    }

    fn end_session(&mut self, status: Option<ExitStatus>) {
        self.shell.stop();
        self.fish = None;
        let _ = self
            .setup
            .places
            .folders
            .remove_pane_messages(self.setup.launch.pane);
        if let Some(status) = status {
            self.events.activity_changed(&self.stage.activity());
            log::info!("a shell ended with status {}", status.0);
        }
        self.events.closed();
        self.is_closed = true;
    }
}
