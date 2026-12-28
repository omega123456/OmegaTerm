use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crossbeam_channel::{Sender, bounded};
use omegaterm_engine::agents::programs::{ProgramSource as _, SystemPrograms};
use omegaterm_engine::command_line::session::PaneInput;
use omegaterm_engine::contract::activity::{FinishedCommand, PaneActivity};
#[cfg(windows)]
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::agents::{PaneFacts, PaneProcesses};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::events::{Event, EventReceiver, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::input::{Key, KeyAction, KeyPress, Modifiers, NamedKey};
use omegaterm_engine::contract::problems::Problem;
use omegaterm_engine::contract::prompt::PromptPart;
use omegaterm_engine::contract::remote::RepeatableLogin;
use omegaterm_engine::contract::requests::{PaneRequest, Request, ServerPaneLaunch};
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::{PaneLaunch, Platform, ShellId};
use omegaterm_engine::contract::snapshot::{
    CellColour, CellWidth, CompletionList, PaneSize, PaneSnapshot, SnapshotRow,
};
use omegaterm_engine::engine::{Engine, EnginePlaces, EngineSetup};
use omegaterm_engine::folders::{BundledFolders, PersonalFolders};
use tempfile::TempDir;

const LONGEST_WAIT: Duration = Duration::from_secs(8);
const LONGEST_PROMPT_WAIT: Duration = Duration::from_millis(1500);
const QUIET_TIME: Duration = Duration::from_millis(40);
const TIME_BETWEEN_LOOKS: Duration = Duration::from_millis(1);

fn has_become_its_program(processes: PaneProcesses) -> bool {
    let shell_names = [ShellId::Bash, ShellId::Zsh, ShellId::Fish].map(|shell| shell.to_string());
    let programs = SystemPrograms::new().unwrap().programs_in(&[processes]);
    let mut in_front = programs.iter().flatten().peekable();
    in_front.peek().is_some() && in_front.all(|program| !shell_names.contains(&program.name))
}

#[derive(Default)]
pub struct Seen {
    events: Vec<Event>,
    snapshot: Arc<PaneSnapshot>,
    activity: PaneActivity,
    last_event: Option<Instant>,
}

pub struct PaneTester {
    pub home: PathBuf,
    pub pane: PaneId,
    pub engine: Engine,
    pub direct_inputs: Option<Sender<PaneInput>>,
    pub seen: Arc<Mutex<Seen>>,
    pub _files: TempDir,
}

pub struct Plan {
    pub shell: ShellId,
    pub settings: Settings,
    pub size: PaneSize,
    pub first_command: Option<String>,
    pub repeated_login: Option<fn(&Path) -> RepeatableLogin>,
    pub finds_agents: bool,
    pub prepare_home: fn(&Path),
}

pub fn usual_settings() -> Settings {
    let mut settings = Settings::default();
    settings.prompt.hidden.insert(PromptPart::Username);
    settings
}

impl Plan {
    pub fn for_shell(shell: ShellId) -> Self {
        Self {
            shell,
            settings: usual_settings(),
            size: PaneSize {
                columns: 100,
                rows: 30,
            },
            first_command: None,
            repeated_login: None,
            finds_agents: false,
            prepare_home: |_| {},
        }
    }
}

fn start_engine(plan: &Plan, home: &Path, send_event: EventReceiver) -> Engine {
    let folders = PersonalFolders::in_home(home);
    let bundled = BundledFolders::of_current_program().unwrap();
    if plan.finds_agents {
        let places = EnginePlaces {
            folders,
            bundled,
            rule_publisher: None,
        };
        return Engine::open(places, send_event).unwrap().engine;
    }
    let setup = EngineSetup {
        folders,
        bundled,
        settings: plan.settings.clone(),
        send_event,
    };
    Engine::start(setup).unwrap()
}

fn request_to_open(launch: PaneLaunch, size: PaneSize, login: Option<RepeatableLogin>) -> Request {
    match login {
        Some(login) => Request::OpenPaneOnServer(ServerPaneLaunch {
            launch,
            size,
            login,
        }),
        None => Request::OpenPane { launch, size },
    }
}

impl PaneTester {
    pub fn start(plan: Plan) -> Self {
        let files = TempDir::new().unwrap();
        let home = full_path(files.path());
        (plan.prepare_home)(&home);
        let seen = Arc::new(Mutex::new(Seen::default()));
        let receiver = Arc::clone(&seen);
        let engine = start_engine(
            &plan,
            &home,
            Arc::new(move |event| receiver.lock().unwrap().take(event)),
        );
        let pane = PaneId::unique();
        let launch = PaneLaunch {
            pane,
            shell: plan.shell,
            folder: home.clone(),
            first_command: plan.first_command,
            resumed_agent: None,
            is_agent_wanted_now: false,
        };
        let login = plan.repeated_login.map(|login| login(&home));
        engine.request(request_to_open(launch, plan.size, login));
        Self {
            home,
            pane,
            engine,
            direct_inputs: None,
            seen,
            _files: files,
        }
    }

    #[cfg(unix)]
    pub fn tell_session(&self, input: PaneInput) {
        self.direct_inputs.as_ref().unwrap().send(input).unwrap();
    }

    pub fn ask(&self, request: PaneRequest) {
        if let Some(inputs) = &self.direct_inputs {
            inputs.send(PaneInput::Request(request)).unwrap();
            return;
        }
        self.engine.request(Request::Pane {
            pane: self.pane,
            request,
        });
    }

    pub fn press(&self, press: KeyPress) {
        self.ask(PaneRequest::PressKey(press));
    }

    pub fn press_named(&self, key: NamedKey) {
        self.press(named(key, Modifiers::default()));
    }

    pub fn press_control(&self, letter: char) {
        self.press(KeyPress {
            key: Key::Character(letter),
            modifiers: Modifiers {
                control: true,
                ..Modifiers::default()
            },
            produced_text: None,
            action: KeyAction::Press,
        });
    }

    pub fn type_text(&self, text: &str) {
        for character in text.chars() {
            self.press(KeyPress {
                key: Key::Character(character),
                modifiers: Modifiers::default(),
                produced_text: Some(character.into()),
                action: KeyAction::Press,
            });
        }
    }

    pub fn snapshot(&self) -> Arc<PaneSnapshot> {
        Arc::clone(&self.seen.lock().unwrap().snapshot)
    }

    pub fn activity(&self) -> PaneActivity {
        self.seen.lock().unwrap().activity.clone()
    }

    pub fn events(&self) -> Vec<Event> {
        self.seen.lock().unwrap().events.clone()
    }

    fn problems(&self) -> Vec<Problem> {
        self.events()
            .into_iter()
            .filter_map(|event| match event {
                Event::ProblemFound(problem) => Some(problem),
                _ => None,
            })
            .collect()
    }

    pub fn pane_events(&self) -> Vec<PaneEvent> {
        self.events()
            .into_iter()
            .filter_map(|event| match event {
                Event::Pane { event, .. } => Some(event),
                _ => None,
            })
            .collect()
    }

    pub fn finished_commands(&self) -> Vec<FinishedCommand> {
        self.pane_events()
            .into_iter()
            .filter_map(|event| match event {
                PaneEvent::CommandFinished(command) => Some(command),
                _ => None,
            })
            .collect()
    }

    pub fn facts(&self) -> PaneFacts {
        if let Some(inputs) = &self.direct_inputs {
            let (sender, answers) = bounded(1);
            inputs.send(PaneInput::ReportFacts(sender)).unwrap();
            return answers.recv_timeout(LONGEST_WAIT).unwrap().pane;
        }
        self.engine.pane_facts().remove(0)
    }

    pub fn output(&self) -> String {
        rows_text(&self.snapshot().output_rows)
    }

    pub fn command_line(&self) -> String {
        self.snapshot()
            .command_line
            .as_ref()
            .map(|line| rows_text(&line.rows))
            .unwrap_or_default()
    }

    pub fn wait_until(&self, what: &str, is_true: impl Fn(&Self) -> bool) {
        assert!(
            self.wait_until_within(LONGEST_WAIT, is_true),
            "waited in vain until {what}\nproblems: {:?}\nactivity: {:?}\noutput:\n{}\ncommand line:\n{}\n",
            self.problems(),
            self.activity(),
            self.output(),
            self.command_line()
        );
    }

    fn wait_until_within(&self, longest_wait: Duration, is_true: impl Fn(&Self) -> bool) -> bool {
        let give_up = Instant::now() + longest_wait;
        let mut condition_met = is_true(self);
        while !condition_met && Instant::now() < give_up {
            std::thread::sleep(TIME_BETWEEN_LOOKS);
            condition_met = is_true(self);
        }
        condition_met
    }

    pub fn wait_for_command_line(&self) {
        self.wait_until("the command line is ready", |tester| {
            let is_waiting = tester.activity() == PaneActivity::WaitingForCommand;
            is_waiting && tester.snapshot().command_line.is_some()
        });
    }

    pub fn is_program_in_front(&self) -> bool {
        let processes = self.facts().processes;
        let is_shell_in_front = processes.foreground_group == processes.shell;
        let is_in_front = !is_shell_in_front && has_become_its_program(processes);
        self.activity().is_running() && (is_in_front || cfg!(windows))
    }

    pub fn wait_until_quiet(&self) {
        let asked = Instant::now();
        while self.last_event().max(Some(asked)).unwrap().elapsed() < QUIET_TIME {
            std::thread::sleep(TIME_BETWEEN_LOOKS);
        }
    }

    fn last_event(&self) -> Option<Instant> {
        self.seen.lock().unwrap().last_event
    }

    pub fn wait_for_command_or_scrolled_output(&self) {
        self.wait_until("the pane is drawn again", |tester| {
            !tester.snapshot().output_rows.is_empty()
        });
    }

    pub fn wait_for_output(&self, text: &str) {
        self.wait_until(&format!("the output has {text:?}"), |tester| {
            tester.output().contains(text)
        });
    }

    pub fn wait_for_typed(&self, text: &str) {
        self.wait_until(&format!("the command line has {text:?}"), |tester| {
            tester.command_line().contains(text)
        });
    }

    pub fn ask_text(&self, text: &str) {
        self.ask(PaneRequest::TypeText(text.into()));
    }

    #[cfg(unix)]
    pub fn pane_path(&self, name: &str) -> PathBuf {
        let folder = PersonalFolders::in_home(&self.home).pane_messages(self.pane);
        folder.join(name)
    }

    #[cfg(unix)]
    pub fn pane_file(&self, name: &str) -> String {
        fs::read_to_string(self.pane_path(name)).unwrap()
    }

    pub fn has_output_colour(&self, text: &str, role: &str) -> bool {
        self.snapshot()
            .output_rows
            .iter()
            .any(|row| has_coloured_text(row, text, role))
    }

    pub fn has_command_line_colour(&self, text: &str, role: &str) -> bool {
        let snapshot = self.snapshot();
        let Some(line) = &snapshot.command_line else {
            return false;
        };
        line.rows
            .iter()
            .any(|row| has_coloured_text(row, text, role))
    }

    #[cfg(unix)]
    pub fn command_line_rows(&self) -> usize {
        self.snapshot()
            .command_line
            .as_ref()
            .map_or(0, |line| line.rows.len())
    }

    #[cfg(unix)]
    pub fn command_line_cursor_column(&self) -> Option<usize> {
        let snapshot = self.snapshot();
        let cursor = snapshot.command_line.as_ref()?.cursor?;
        Some(cursor.column)
    }

    pub fn enter(&self, command: &str) {
        self.ask_text(command);
        self.press_named(NamedKey::Enter);
    }

    #[track_caller]
    pub fn press_enter_and_wait_for_the_next_prompt(&self) {
        let lines_before_enter = self.snapshot().output_rows.len();
        self.press_named(NamedKey::Enter);
        let prompt_returned = self.wait_until_within(LONGEST_PROMPT_WAIT, |tester| {
            let snapshot = tester.snapshot();
            let has_committed_line = snapshot.output_rows.len() > lines_before_enter;
            let has_editable_prompt = snapshot
                .command_line
                .as_ref()
                .is_some_and(|line| line.cursor.is_some());
            has_committed_line && has_editable_prompt
        });
        assert!(
            prompt_returned,
            "Enter did not commit a line and return an editable prompt"
        );
    }

    pub fn press_tab_until_completed(&self, expected: &str) {
        self.wait_for_command_line();
        self.press_named(NamedKey::Tab);
        self.wait_until(&format!("{expected:?} is offered"), |tester| {
            tester.offers(expected) || tester.command_line().contains(expected.trim_end())
        });
    }

    fn offers(&self, expected: &str) -> bool {
        self.completions()
            .entries
            .iter()
            .any(|completion| completion.text.eq_ignore_ascii_case(expected))
    }

    pub fn completions(&self) -> CompletionList {
        self.snapshot()
            .command_line
            .as_ref()
            .and_then(|line| line.completions.clone())
            .unwrap_or_default()
    }

    #[cfg(windows)]
    pub fn agent_status(&self) -> Option<AgentStatus> {
        let mut latest_events = self.pane_events().into_iter().rev();
        let last_change = latest_events.find_map(|event| match event {
            PaneEvent::AgentChanged(report) => Some(report),
            _ => None,
        });
        last_change.flatten().map(|report| report.status)
    }

    pub fn run(&self, command: &str) -> FinishedCommand {
        self.wait_for_command_line();
        let finished_before = self.finished_commands().len();
        self.enter(command);
        self.wait_until(&format!("{command:?} has finished"), |tester| {
            tester.finished_commands().len() > finished_before
        });
        self.wait_for_command_line();
        self.finished_commands().remove(finished_before)
    }
}

impl Seen {
    pub fn take(&mut self, event: Event) {
        if let Event::Pane { event, .. } = &event {
            self.note(event);
        }
        self.last_event = Some(Instant::now());
        self.events.push(event);
    }

    fn note(&mut self, event: &PaneEvent) {
        match event {
            PaneEvent::ScreenChanged(snapshot) => self.snapshot = Arc::clone(snapshot),
            PaneEvent::ActivityChanged(activity) => {
                self.activity = activity.clone();
                let mut snapshot = (*self.snapshot).clone();
                snapshot.command_line = None;
                self.snapshot = Arc::new(snapshot);
            }
            _ => {}
        }
    }
}

pub fn default_shell() -> ShellId {
    ShellId::system_default(Platform::current())
}

pub fn waiting_pane() -> PaneTester {
    let tester = PaneTester::start(Plan::for_shell(default_shell()));
    tester.wait_for_command_line();
    tester
}

#[cfg(unix)]
fn full_path(folder: &Path) -> PathBuf {
    fs::canonicalize(folder).unwrap()
}

#[cfg(windows)]
fn full_path(folder: &Path) -> PathBuf {
    let path = fs::canonicalize(folder).unwrap();
    let path = path.to_str().unwrap();
    path.strip_prefix(r"\\?\").unwrap_or(path).into()
}

pub fn named(key: NamedKey, modifiers: Modifiers) -> KeyPress {
    KeyPress {
        key: Key::Named(key),
        modifiers,
        produced_text: None,
        action: KeyAction::Press,
    }
}

pub fn character_with(
    character: char,
    modifiers: Modifiers,
    produced_text: Option<&str>,
) -> KeyPress {
    KeyPress {
        key: Key::Character(character),
        modifiers,
        produced_text: produced_text.map(Into::into),
        action: KeyAction::Press,
    }
}

pub fn row_text(row: &SnapshotRow) -> String {
    let text: String = row
        .cells
        .iter()
        .filter(|cell| cell.width != CellWidth::CoveredByPrevious)
        .map(|cell| cell.character)
        .collect();
    text.trim_end().into()
}

pub fn rows_text(rows: &[Arc<SnapshotRow>]) -> String {
    rows.iter()
        .map(|row| row_text(row) + "\n")
        .collect::<String>()
}

pub fn has_coloured_text(row: &SnapshotRow, text: &str, role: &str) -> bool {
    let wanted = CellColour::Role(ColourRole::from_name(role).unwrap());
    let coloured: String = row
        .cells
        .iter()
        .filter(|cell| cell.style.foreground == wanted)
        .map(|cell| cell.character)
        .collect();
    coloured.contains(text)
}
