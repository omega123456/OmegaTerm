mod agent_rules;
mod agent_watch;
mod saved_files;
mod worktrees;

use std::collections::{HashMap, HashSet};
use std::io;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crossbeam_channel::{Sender, bounded, unbounded};

use crate::agents::rule_updates::Publisher;
use crate::command_line::history_import::{self, HistoryPlaces};
use crate::command_line::session::{
    PaneInput, PaneSession, SessionLinks, SessionOptions, SessionPlaces, SessionSetup,
};
use crate::contract::agents::PaneFacts;
use crate::contract::colours::ColourPalette;
use crate::contract::events::{Event, EventReceiver, PaneEvent};
use crate::contract::identifiers::PaneId;
use crate::contract::input::KeyboardLayout;
use crate::contract::problems::Problem;
use crate::contract::requests::Request;
use crate::contract::settings::Settings;
use crate::contract::shells::{PaneLaunch, Platform};
use crate::contract::snapshot::PaneSize;
use crate::folders::{BundledFolders, PersonalFolders};
use crate::settings::themes::palette_with_changes;
use crate::shells::catalogue::PlacesToLook;
use crate::shells::remote::linux_folder::WantedFolder;

use agent_rules::{RefreshSetup, RuleRefresh};
use agent_watch::{AgentWatch, WatchMessage, WatchSetup, tab_names_in};
use saved_files::SavedFiles;
pub use saved_files::SavedState;
use worktrees::{WorktreeDesk, wait_for_end_of_creation};

const WAITING_OUTPUTS: usize = 4;
const LONGEST_WAIT_FOR_FACTS: Duration = Duration::from_millis(200);

pub struct EngineSetup {
    pub folders: PersonalFolders,
    pub bundled: BundledFolders,
    pub settings: Settings,
    pub send_event: EventReceiver,
}

pub struct EnginePlaces {
    pub folders: PersonalFolders,
    pub bundled: BundledFolders,
    pub rule_publisher: Option<Publisher>,
}

pub struct OpenedEngine {
    pub engine: Engine,
    pub saved: SavedState,
}

pub struct Engine {
    places: SessionPlaces,
    send_event: EventReceiver,
    state: Arc<Mutex<EngineState>>,
    saved_files: Option<SavedFiles>,
    agent_watch: Option<AgentWatch>,
    rule_refresh: Option<RuleRefresh>,
    worktree_desk: WorktreeDesk,
}

struct EngineState {
    settings: Settings,
    keyboard_layout: Option<KeyboardLayout>,
    panes: HashMap<PaneId, OpenPane>,
}

struct OpenPane {
    inputs: Sender<PaneInput>,
    thread: JoinHandle<()>,
}

impl EngineState {
    fn options(&self) -> SessionOptions {
        SessionOptions::new(&self.settings, self.keyboard_layout.clone())
    }

    fn use_settings(&mut self, settings: Settings) {
        self.settings = settings;
        self.tell_all(&PaneInput::UseOptions(self.options()));
    }

    fn tell_all(&self, input: &PaneInput) {
        for pane in self.panes.values() {
            let _ = pane.inputs.send(input.clone());
        }
    }

    fn ask_for_facts(&self, receiver: &Sender<PaneFacts>) -> HashSet<PaneId> {
        let question = PaneInput::ReportFacts(receiver.clone());
        self.panes
            .iter()
            .filter(|(_, pane)| pane.inputs.send(question.clone()).is_ok())
            .map(|(id, _)| *id)
            .collect()
    }

    fn all_inputs(&self) -> Vec<Sender<PaneInput>> {
        self.panes
            .values()
            .map(|pane| pane.inputs.clone())
            .collect()
    }

    fn close_and_take(&mut self, panes: &[PaneId]) -> Vec<OpenPane> {
        let closing: Vec<OpenPane> = panes
            .iter()
            .filter_map(|pane| self.panes.remove(pane))
            .collect();
        for pane in &closing {
            let _ = pane.inputs.send(PaneInput::Close);
        }
        closing
    }

    fn forget_finished_panes(&mut self) {
        self.panes.retain(|_, pane| !pane.thread.is_finished());
    }
}

impl Engine {
    pub fn start(setup: EngineSetup) -> io::Result<Self> {
        setup.folders.remove_all_pane_messages()?;
        setup.folders.create()?;
        setup.bundled.make_runtime_libraries_findable()?;
        let home = setup.folders.home();
        Ok(Self {
            places: SessionPlaces {
                folders: setup.folders,
                bundled: setup.bundled,
                home,
            },
            send_event: setup.send_event,
            state: Arc::new(Mutex::new(EngineState {
                settings: setup.settings,
                keyboard_layout: None,
                panes: HashMap::new(),
            })),
            saved_files: None,
            agent_watch: None,
            rule_refresh: None,
            worktree_desk: WorktreeDesk::default(),
        })
    }

    pub fn open(places: EnginePlaces, send_event: EventReceiver) -> io::Result<OpenedEngine> {
        let folders = places.folders.clone();
        let mut engine = Self::start(EngineSetup {
            folders: places.folders,
            bundled: places.bundled,
            settings: Settings::default(),
            send_event,
        })?;
        let opened = SavedFiles::open(&folders, engine.receiver_that_applies_settings())?;
        engine.use_settings(Settings::clone(&opened.state.settings));
        engine.saved_files = Some(opened.files);
        engine.watch_agents(places.rule_publisher);
        Ok(OpenedEngine {
            engine,
            saved: opened.state,
        })
    }

    fn watch_agents(&mut self, publisher: Option<Publisher>) {
        let watch = AgentWatch::start(WatchSetup {
            places: self.places.clone(),
            state: Arc::clone(&self.state),
            send_event: Arc::clone(&self.send_event),
        });
        self.send_event = watch.receiver_that_also_tells_the_watch(Arc::clone(&self.send_event));
        self.rule_refresh = publisher.map(|publisher| {
            RuleRefresh::start(RefreshSetup {
                places: self.places.clone(),
                publisher,
                state: Arc::clone(&self.state),
                watch: watch.messages(),
            })
        });
        self.agent_watch = Some(watch);
    }

    fn tell_agent_watch(&self, message: WatchMessage) {
        if let Some(watch) = &self.agent_watch {
            watch.tell(message);
        }
    }

    fn receiver_that_applies_settings(&self) -> EventReceiver {
        let state = Arc::clone(&self.state);
        let send_event = Arc::clone(&self.send_event);
        Arc::new(move |event| {
            apply_settings_from(&event, &state);
            send_event(event);
        })
    }

    pub fn request(&self, request: Request) {
        match request {
            Request::OpenPane { launch, size } => self.open_pane(launch, size),
            Request::ClosePane(pane) => self.tell(pane, PaneInput::Close),
            Request::StopAllPanes => self.stop_all_panes(),
            Request::Pane { pane, request } => self.tell(pane, PaneInput::Request(request)),
            Request::UseKeyboardLayout(layout) => self.use_keyboard_layout(layout),
            Request::FindShells => self.find_shells(),
            Request::ImportHistory => self.import_history(),
            Request::Settings(request) => {
                self.with_saved_files(|files| files.change_settings(request));
            }
            Request::Remember(request) => self.with_saved_files(|files| files.remember(request)),
            Request::SaveLayout(layout) => {
                self.tell_agent_watch(WatchMessage::TabNames(tab_names_in(&layout)));
                self.with_saved_files(|files| files.save_layout(layout));
            }
            Request::Layouts(request) => {
                self.with_saved_files(|files| files.change_saved_layouts(request));
            }
            Request::Snapshots(request) => {
                self.with_saved_files(|files| files.change_snapshots(request));
            }
            Request::ReportVisiblePanes(visible) => {
                self.tell_agent_watch(WatchMessage::VisiblePanes(visible));
            }
            Request::Notices(request) => self.tell_agent_watch(WatchMessage::Notices(request)),
            Request::Worktrees(request) => self.use_worktrees(request),
        }
    }

    pub fn use_settings(&self, settings: Settings) {
        self.state().use_settings(settings);
    }

    fn with_saved_files(&self, use_files: impl FnOnce(&SavedFiles)) {
        self.saved_files.as_ref().map_or_else(
            || log::warn!("this engine was started without saved files"),
            use_files,
        );
    }

    pub fn pane_facts(&self) -> Vec<PaneFacts> {
        collect_facts(&self.state).answers
    }

    fn state(&self) -> MutexGuard<'_, EngineState> {
        lock(&self.state)
    }

    fn tell(&self, pane: PaneId, input: PaneInput) {
        if let Some(pane) = self.state().panes.get(&pane) {
            let _ = pane.inputs.send(input);
        }
    }

    fn use_keyboard_layout(&self, layout: KeyboardLayout) {
        let mut state = self.state();
        state.keyboard_layout = Some(layout);
        state.tell_all(&PaneInput::UseOptions(state.options()));
    }

    fn open_pane(&self, launch: PaneLaunch, size: PaneSize) {
        let (inputs, waiting_inputs) = unbounded();
        let (outputs, waiting_outputs) = bounded(WAITING_OUTPUTS);
        let mut state = self.state();
        state.forget_finished_panes();
        let plan = PanePlan {
            pane: launch.pane,
            launch,
            size,
            options: state.options(),
            palette: Arc::new(palette_with_changes(
                state.settings.look.theme,
                [&state.settings.colors],
            )),
            places: self.places.clone(),
            links: SessionLinks {
                send_event: Arc::clone(&self.send_event),
                inputs: inputs.clone(),
                outputs,
            },
        };
        let pane = plan.pane;
        let thread = thread::spawn(move || {
            let run = |session: PaneSession| session.run(&waiting_inputs, waiting_outputs);
            let _ = plan.start().map(run);
        });
        state.panes.insert(pane, OpenPane { inputs, thread });
    }

    fn stop_all_panes(&self) {
        let panes = self.take_panes();
        let creation = self.worktree_desk.stop();
        let send_event = Arc::clone(&self.send_event);
        thread::spawn(move || {
            wait_for_end_of(panes);
            wait_for_end_of_creation(creation);
            send_event(Event::AllPanesStopped);
        });
    }

    fn take_panes(&self) -> Vec<OpenPane> {
        let mut state = self.state();
        state.tell_all(&PaneInput::Close);
        std::mem::take(&mut state.panes).into_values().collect()
    }

    fn find_shells(&self) {
        let send_event = Arc::clone(&self.send_event);
        thread::spawn(move || {
            let shells = PlacesToLook::on_this_computer().shells(Platform::current());
            send_event(Event::ShellsFound(shells));
        });
    }

    fn import_history(&self) {
        let send_event = Arc::clone(&self.send_event);
        let places = HistoryPlaces {
            home: self.places.home.clone(),
            fish_data: self.places.folders.fish_data(),
        };
        let panes = self.state().all_inputs();
        thread::spawn(move || match history_import::import(&places) {
            Ok(entries) => {
                merge_history_in(&panes);
                send_event(Event::HistoryImported { entries });
            }
            Err(error) => send_event(Event::ProblemFound(Problem::HistoryNotImported {
                reason: error.to_string(),
            })),
        });
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        wait_for_end_of(self.take_panes());
        wait_for_end_of_creation(self.worktree_desk.stop());
    }
}

struct CollectedFacts {
    asked_panes: HashSet<PaneId>,
    answers: Vec<PaneFacts>,
}

fn collect_facts(state: &Mutex<EngineState>) -> CollectedFacts {
    let (sender, answers) = unbounded();
    let asked_panes = lock(state).ask_for_facts(&sender);
    drop(sender);
    let give_up = Instant::now() + LONGEST_WAIT_FOR_FACTS;
    CollectedFacts {
        asked_panes,
        answers: std::iter::from_fn(|| answers.recv_deadline(give_up).ok()).collect(),
    }
}

fn apply_settings_from(event: &Event, state: &Mutex<EngineState>) {
    if let Event::SettingsChanged(settings) = event {
        lock(state).use_settings(Settings::clone(settings));
    }
}

fn lock(state: &Mutex<EngineState>) -> MutexGuard<'_, EngineState> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

fn merge_history_in(panes: &[Sender<PaneInput>]) {
    for pane in panes {
        let _ = pane.send(PaneInput::MergeHistory);
    }
}

fn wait_for_end_of(panes: Vec<OpenPane>) {
    for pane in panes {
        if pane.thread.join().is_err() {
            log::warn!("a pane stopped with a mistake");
        }
    }
}

struct PanePlan {
    pane: PaneId,
    launch: PaneLaunch,
    size: PaneSize,
    options: SessionOptions,
    palette: Arc<ColourPalette>,
    places: SessionPlaces,
    links: SessionLinks,
}

impl PanePlan {
    fn start(self) -> Option<PaneSession> {
        let pane = self.pane;
        let send_event = Arc::clone(&self.links.send_event);
        let started = self.session_setup().and_then(PaneSession::start);
        started
            .inspect_err(|error| {
                send_event(Event::ProblemFound(Problem::ShellNotStarted {
                    pane,
                    reason: error.to_string(),
                }));
                send_event(Event::Pane {
                    pane,
                    event: PaneEvent::Closed,
                });
            })
            .ok()
    }

    fn session_setup(self) -> io::Result<SessionSetup> {
        let wanted = &self.launch.shell;
        let shell = PlacesToLook::on_this_computer()
            .find(wanted)
            .filter(|_| wanted.platform() == Platform::current())
            .ok_or_else(|| {
                let name = wanted.label();
                io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("{name} is not installed on this computer"),
                )
            })?;
        let folder = WantedFolder {
            shell: &shell.id,
            folder: &self.launch.folder,
            otherwise: &self.places.home,
        }
        .start_folder();
        Ok(SessionSetup {
            launch: PaneLaunch {
                folder,
                ..self.launch
            },
            shell,
            size: self.size,
            palette: self.palette,
            options: self.options,
            places: self.places,
            links: self.links,
        })
    }
}
