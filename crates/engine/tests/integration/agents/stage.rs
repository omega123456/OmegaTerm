use std::collections::HashMap;
use std::iter;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use omegaterm_engine::agents::catalogue::Catalogue;
use omegaterm_engine::agents::conversations::hook_reports::{ConversationReport, HookReports};
use omegaterm_engine::agents::login::Variables;
use omegaterm_engine::agents::programs::{FollowedProgram, ProgramSource, RunningProgram};
use omegaterm_engine::agents::rules::{RuleFolders, RuleLibrary};
use omegaterm_engine::agents::tracker::{
    AgentKnowledge, AgentTracker, Moment, TrackedWorktree, TrackerUpdate, TrackingPanes,
};
use omegaterm_engine::contract::activity::{ExitStatus, FinishedCommand};
use omegaterm_engine::contract::agents::{
    AgentReport, AgentStatus, PaneFacts, PaneProcesses, PaneVisibility, ScreenText,
};
use omegaterm_engine::contract::background_agents::BackgroundAgent;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::layout::PaneAgent;
use omegaterm_engine::contract::notices::NoticeEvent;
use omegaterm_engine::folders::{BundledFolders, PersonalFolders};

pub const LOOK_TIME: Duration = Duration::from_secs(1);

const SHELL: u32 = 100;

pub const ON_SCREEN: PaneVisibility = PaneVisibility {
    is_on_screen: true,
    is_app_in_front: true,
};
pub const IN_ANOTHER_TAB: PaneVisibility = PaneVisibility {
    is_on_screen: false,
    is_app_in_front: true,
};
pub const APP_IN_BACKGROUND: PaneVisibility = PaneVisibility {
    is_on_screen: true,
    is_app_in_front: false,
};

pub fn built_in_catalogue() -> Catalogue {
    let bundled = BundledFolders::of_current_program().unwrap();
    Catalogue::load(&bundled.agents()).unwrap()
}

pub fn built_in_library(catalogue: &Catalogue) -> RuleLibrary {
    let bundled = BundledFolders::of_current_program().unwrap();
    let nobody = PersonalFolders::in_home(Path::new("a home folder that does not exist"));
    RuleLibrary::load(catalogue, &RuleFolders::new(&bundled, &nobody))
}

pub fn program(command_line: &[&str]) -> RunningProgram {
    RunningProgram {
        name: command_line[0].into(),
        arguments: command_line.iter().map(ToString::to_string).collect(),
        ..RunningProgram::default()
    }
}

pub fn screen_text(text: &str) -> Arc<ScreenText> {
    Arc::new(ScreenText {
        lines: text.lines().map(str::to_owned).collect(),
    })
}

#[derive(Clone, Debug, Default)]
struct ScriptedPrograms {
    script: Arc<Mutex<ProgramScript>>,
}

#[derive(Debug, Default)]
struct ProgramScript {
    programs_by_shell: HashMap<u32, Vec<RunningProgram>>,
    passes: usize,
    exit_status: Option<ExitStatus>,
    variables: Option<Variables>,
    background_programs: HashMap<u32, u64>,
    late_report: Option<LateReport>,
}

#[derive(Debug)]
pub struct LateReport {
    pub reports: HookReports,
    pub report: ConversationReport,
}

impl ProgramSource for ScriptedPrograms {
    fn programs_in(&mut self, panes: &[PaneProcesses]) -> Vec<Vec<RunningProgram>> {
        let mut script = self.script.lock().unwrap();
        script.passes += 1;
        panes
            .iter()
            .map(|pane| script.programs_by_shell.get(&pane.shell.unwrap()).cloned())
            .map(Option::unwrap_or_default)
            .collect()
    }

    fn follow(&self, _program: u32) -> Option<Box<dyn FollowedProgram>> {
        Some(Box::new(self.clone()))
    }

    fn variables_of(&self, _program: u32) -> Option<Variables> {
        self.script.lock().unwrap().variables.clone()
    }

    fn second_of_start(&self, program: u32) -> Option<u64> {
        let mut script = self.script.lock().unwrap();
        if let Some(late) = script.late_report.take() {
            late.reports.keep(&late.report).unwrap();
        }
        script
            .background_programs
            .get(&program)
            .copied()
            .or_else(|| {
                script
                    .programs_by_shell
                    .values()
                    .flatten()
                    .find(|running| running.id == program)
                    .map(|running| running.started)
            })
    }
}

impl FollowedProgram for ScriptedPrograms {
    fn exit_status(&self) -> Option<ExitStatus> {
        self.script.lock().unwrap().exit_status
    }
}

pub struct Stage {
    pub tracker: AgentTracker,
    pub facts: PaneFacts,
    pub reports: Vec<Option<AgentReport>>,
    pub notices: Vec<NoticeEvent>,
    pub resumable: Vec<Option<PaneAgent>>,
    pub background_agents: Vec<Vec<BackgroundAgent>>,
    pub next_update: Option<Instant>,
    pub clock: SystemTime,
    pub other_panes: Vec<PaneFacts>,
    pub local_folders: HashMap<PaneId, PathBuf>,
    pub worktrees: HashMap<PaneId, TrackedWorktree>,
    programs: ScriptedPrograms,
    now: Instant,
}

impl Stage {
    pub fn new() -> Self {
        let catalogue = Arc::new(built_in_catalogue());
        let library = built_in_library(&catalogue);
        let programs = ScriptedPrograms::default();
        let knowledge = AgentKnowledge { catalogue, library };
        let mut facts = PaneFacts::new(PaneId::from_number(1));
        facts.processes.shell = Some(SHELL);
        facts.visibility = ON_SCREEN;
        Self {
            tracker: AgentTracker::new(knowledge, Box::new(programs.clone())),
            facts,
            reports: Vec::new(),
            notices: Vec::new(),
            resumable: Vec::new(),
            background_agents: Vec::new(),
            next_update: None,
            clock: SystemTime::UNIX_EPOCH,
            other_panes: Vec::new(),
            local_folders: HashMap::new(),
            worktrees: HashMap::new(),
            programs,
            now: Instant::now(),
        }
    }

    pub fn with_agent(name: &str) -> Self {
        let mut stage = Self::new();
        stage.start_command(name);
        stage.wait(LOOK_TIME);
        stage
    }

    pub const fn now(&self) -> Instant {
        self.now
    }

    pub fn passes(&self) -> usize {
        self.programs.script.lock().unwrap().passes
    }

    pub fn start_command(&mut self, name: &str) {
        self.facts.command.running_since = Some(self.now);
        self.start_program(name);
        self.update();
    }

    pub fn start_program(&self, name: &str) {
        let mut script = self.programs.script.lock().unwrap();
        script
            .programs_by_shell
            .insert(SHELL, vec![program(&[name])]);
    }

    pub fn start_programs(&mut self, programs: Vec<RunningProgram>) {
        self.facts.command.running_since = Some(self.now);
        let mut script = self.programs.script.lock().unwrap();
        script.programs_by_shell.insert(SHELL, programs);
        drop(script);
        self.update();
    }

    pub fn replace_programs(&self, programs: Vec<RunningProgram>) {
        let mut script = self.programs.script.lock().unwrap();
        script.programs_by_shell.insert(SHELL, programs);
    }

    pub fn set_variables(&self, variables: &[(&str, &str)]) {
        let mut script = self.programs.script.lock().unwrap();
        let owned = |(name, value): &(&str, &str)| ((*name).into(), (*value).into());
        script.variables = Some(variables.iter().map(owned).collect());
    }

    pub fn change_report_when_confirming_process(&self, late: LateReport) {
        self.programs.script.lock().unwrap().late_report = Some(late);
    }

    pub fn start_in_background(&self, program: u32, second: u64) {
        let mut script = self.programs.script.lock().unwrap();
        script.background_programs.insert(program, second);
    }

    pub fn end_in_background(&self, program: u32) {
        let mut script = self.programs.script.lock().unwrap();
        script.background_programs.remove(&program);
    }

    pub fn start_in_other_pane(&mut self, pane: PaneFacts, programs: Vec<RunningProgram>) {
        let shell = pane.processes.shell.unwrap();
        let mut script = self.programs.script.lock().unwrap();
        script.programs_by_shell.insert(shell, programs);
        drop(script);
        self.other_panes.push(pane);
        self.update();
    }

    pub fn hide_variables(&self) {
        self.programs.script.lock().unwrap().variables = None;
    }

    pub fn end_program(&self) {
        let mut script = self.programs.script.lock().unwrap();
        script.programs_by_shell.clear();
    }

    pub fn end_command(&mut self, exit_status: i32) {
        self.end_program();
        self.facts.command.running_since = None;
        self.facts.command.last_exit_status = Some(ExitStatus(exit_status));
        self.update();
    }

    pub fn end_command_without_status(&mut self) {
        self.end_program();
        self.facts.command.running_since = None;
        self.facts.command.last_exit_status = None;
        self.update();
    }

    pub fn finish_command(&mut self, finished: FinishedCommand) {
        self.end_program();
        self.facts.command.running_since = None;
        self.facts.command.last_exit_status = finished.known_exit_status();
        self.tracker
            .note_finished_command(self.facts.pane, finished);
        self.update();
    }

    pub fn program_ends_with(&self, exit_status: i32) {
        let mut script = self.programs.script.lock().unwrap();
        script.exit_status = Some(ExitStatus(exit_status));
    }

    pub fn print(&mut self, text: &str) {
        self.facts.screen.live_bottom = screen_text(text);
        self.facts.screen.last_output = Some(self.now);
        self.update();
    }

    pub fn show(&mut self, text: &str) {
        self.print(text);
        self.wait(LOOK_TIME);
    }

    pub fn press_interrupt_key(&mut self) {
        self.facts.last_interrupt_key = Some(self.now);
    }

    pub fn press_control_c(&mut self) {
        self.press_interrupt_key();
        self.facts.last_control_c = Some(self.now);
    }

    pub fn look_from(&mut self, visibility: PaneVisibility) {
        self.facts.visibility = visibility;
        self.update();
    }

    pub fn wait(&mut self, duration: Duration) {
        let end = self.now + duration;
        while let Some(due) = self.next_update.filter(|due| *due <= end) {
            self.now = due;
            self.update();
        }
        self.now = end;
        self.update();
    }

    pub fn update(&mut self) {
        let moment = Moment {
            instant: self.now,
            clock: self.clock,
        };
        let panes: Vec<PaneFacts> = iter::once(&self.facts)
            .chain(&self.other_panes)
            .cloned()
            .collect();
        let panes = TrackingPanes {
            facts: &panes,
            local_folders: &self.local_folders,
        };
        let update = self.tracker.update_with_folders(panes, moment);
        self.keep(update);
    }

    pub fn becomes_quiet_within(&mut self, most_updates: usize) -> bool {
        let mut updates = 0;
        while let Some(due) = self.next_update.filter(|_| updates < most_updates) {
            self.now = due;
            self.update();
            updates += 1;
        }
        self.next_update.is_none()
    }

    pub fn wait_without_pane(&mut self, duration: Duration) {
        self.now += duration;
        self.close_pane();
    }

    pub fn close_pane(&mut self) {
        let moment = Moment {
            instant: self.now,
            clock: self.clock,
        };
        let panes = TrackingPanes {
            facts: &self.other_panes,
            local_folders: &self.local_folders,
        };
        let update = self.tracker.update_with_folders(panes, moment);
        self.keep(update);
    }

    fn keep(&mut self, update: TrackerUpdate) {
        let reports = update.reports.into_iter().map(|report| report.report);
        self.reports.extend(reports);
        self.notices.extend(update.notices);
        let resumable = update.resumable.into_iter().map(|change| change.agent);
        self.resumable.extend(resumable);
        self.background_agents.extend(update.background_agents);
        self.next_update = update.next_update;
        self.worktrees = update.worktrees;
    }

    pub fn report(&self) -> Option<&AgentReport> {
        self.reports.last()?.as_ref()
    }

    pub fn status(&self) -> Option<AgentStatus> {
        self.report().map(|report| report.status)
    }
}
