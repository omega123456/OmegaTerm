use std::fs;
use std::path::{Path, PathBuf};

use omegaterm_engine::agents::conversations::hook_reports::{ConversationReport, HookReports};
use omegaterm_engine::agents::programs::RunningProgram;
use omegaterm_engine::agents::resumable::ConversationPlaces;
use omegaterm_engine::contract::agents::{AgentId, PaneFacts};
use omegaterm_engine::contract::events::AgentWorktree;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::folders::PersonalFolders;
use tempfile::TempDir;

use super::stage::{LOOK_TIME, LateReport, Stage, program};

const PROGRAM: u32 = 315;
const OTHER_PROGRAM: u32 = 316;
const OTHER_SHELL: u32 = 220;
const OTHER_PANE: u64 = 2;
const STARTED: u64 = 1_700_000_000;
const REUSED: u64 = STARTED + 1;

struct Worktrees {
    stage: Stage,
    reports: HookReports,
    main: PathBuf,
    home: TempDir,
}

impl Worktrees {
    fn new() -> Self {
        let home = TempDir::new().unwrap();
        let reports = PersonalFolders::in_home(home.path()).conversations();
        fs::create_dir_all(&reports).unwrap();
        let main = home.path().join("shop");
        let git = main.join(".git");
        fs::create_dir_all(&git).unwrap();
        fs::write(git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        let mut stage = Stage::new();
        stage.facts.shell = Some(ShellId::Zsh);
        stage.set_variables(&[]);
        stage.local_folders.insert(stage.facts.pane, main.clone());
        stage.tracker.remember_conversations(ConversationPlaces {
            home: home.path().into(),
            reports: reports.clone(),
        });
        Self {
            stage,
            reports: HookReports::in_folder(reports),
            main,
            home,
        }
    }

    fn worktree(&self, name: &str) -> PathBuf {
        let folder = self.home.path().join(name);
        let git = self.main.join(".git/worktrees").join(name);
        fs::create_dir(&folder).unwrap();
        fs::create_dir_all(&git).unwrap();
        fs::write(git.join("HEAD"), format!("ref: refs/heads/{name}\n")).unwrap();
        fs::write(git.join("commondir"), "../..\n").unwrap();
        fs::write(folder.join(".git"), format!("gitdir: {}\n", git.display())).unwrap();
        folder
    }

    fn start(&mut self, started: u64) {
        self.stage.facts.command.text = Some("pi".into());
        self.stage.start_programs(vec![pi(PROGRAM, started)]);
        self.stage.wait(LOOK_TIME);
    }

    fn report_folder(&mut self, folder: &Path) {
        self.reports.keep(&report_for(PROGRAM, folder)).unwrap();
        self.stage.wait(LOOK_TIME);
    }

    fn display(&self) -> Option<&AgentWorktree> {
        self.stage
            .worktrees
            .get(&self.stage.facts.pane)
            .map(|tracked| &tracked.place)
    }
}

fn pi(id: u32, started: u64) -> RunningProgram {
    RunningProgram {
        id,
        started,
        ..program(&["pi"])
    }
}

fn report_for(program: u32, folder: &Path) -> ConversationReport {
    ConversationReport {
        agent: AgentId("pi".into()),
        conversation: None,
        folder: Some(folder.into()),
        program,
        program_started: STARTED,
    }
}

#[test]
fn the_agent_folder_changes_without_a_screen_or_conversation_change() {
    let mut worktrees = Worktrees::new();
    let first = worktrees.worktree("first");
    let second = worktrees.worktree("second");
    worktrees.start(STARTED);
    assert!(worktrees.display().is_none());

    worktrees.report_folder(&first);
    assert_eq!(worktrees.display().unwrap().name, "first");
    let resumable = worktrees.stage.resumable.clone();
    let status_reports = worktrees.stage.reports.clone();

    worktrees
        .reports
        .keep(&report_for(PROGRAM, &first))
        .unwrap();
    worktrees.report_folder(&second);
    assert_eq!(worktrees.display().unwrap().name, "second");
    let main = worktrees.main.clone();
    worktrees.report_folder(&main);
    let display = worktrees.display().unwrap();
    assert_eq!(display.name, "shop");
    assert!(display.repository.as_ref().unwrap().worktree.is_none());
    assert_eq!(worktrees.stage.resumable, resumable);
    assert_eq!(worktrees.stage.reports, status_reports);

    worktrees.stage.end_command(0);
    assert!(worktrees.display().is_none());
}

#[test]
fn claude_worktree_changes_do_not_replace_its_own_resume_records() {
    let mut worktrees = Worktrees::new();
    let first = worktrees.worktree("first");
    worktrees.stage.facts.command.text = Some("claude".into());
    let running = RunningProgram {
        id: PROGRAM,
        started: STARTED,
        ..program(&["claude"])
    };
    worktrees.stage.start_programs(vec![running]);
    worktrees.stage.wait(LOOK_TIME);
    let before = worktrees.stage.resumable.clone();
    let report = ConversationReport {
        agent: AgentId("claude".into()),
        conversation: Some("ignored".into()),
        ..report_for(PROGRAM, &first)
    };
    worktrees.reports.keep(&report).unwrap();
    worktrees.stage.wait(LOOK_TIME);
    assert_eq!(worktrees.display().unwrap().name, "first");
    assert_eq!(worktrees.stage.resumable, before);
}

#[test]
fn two_panes_in_one_repository_use_their_own_process_reports() {
    let mut worktrees = Worktrees::new();
    let first = worktrees.worktree("first");
    let second = worktrees.worktree("second");
    let other_pane = PaneId::from_number(OTHER_PANE);
    let mut facts = PaneFacts::new(other_pane);
    facts.processes.shell = Some(OTHER_SHELL);
    facts.command.running_since = Some(worktrees.stage.now());
    worktrees
        .stage
        .local_folders
        .insert(other_pane, worktrees.main.clone());
    worktrees
        .stage
        .start_in_other_pane(facts, vec![pi(OTHER_PROGRAM, STARTED)]);
    worktrees
        .reports
        .keep(&report_for(OTHER_PROGRAM, &second))
        .unwrap();
    worktrees.start(STARTED);
    worktrees.report_folder(&first);

    assert_eq!(worktrees.display().unwrap().name, "first");
    assert_eq!(worktrees.stage.worktrees[&other_pane].place.name, "second");
    worktrees.stage.close_pane();
    assert!(worktrees.display().is_none());
    assert_eq!(worktrees.stage.worktrees[&other_pane].place.name, "second");
}

#[test]
fn old_reports_do_not_apply_to_a_reused_process_id() {
    let mut worktrees = Worktrees::new();
    let first = worktrees.worktree("first");
    worktrees
        .reports
        .keep(&report_for(PROGRAM, &first))
        .unwrap();
    worktrees.start(REUSED);
    assert!(worktrees.display().is_none());
}

#[test]
fn a_folder_read_that_finishes_after_a_switch_is_not_published() {
    let mut worktrees = Worktrees::new();
    let first = worktrees.worktree("first");
    let second = worktrees.worktree("second");
    worktrees.start(STARTED);
    worktrees
        .stage
        .change_report_when_confirming_process(LateReport {
            reports: worktrees.reports.clone(),
            report: report_for(PROGRAM, &second),
        });
    worktrees.report_folder(&first);
    assert!(worktrees.display().is_none());
    worktrees.stage.wait(LOOK_TIME);
    assert_eq!(worktrees.display().unwrap().name, "second");
}

#[test]
fn non_repository_folders_and_unusable_reports_are_different() {
    let mut worktrees = Worktrees::new();
    worktrees.start(STARTED);
    let folder = worktrees.home.path().join("notes");
    fs::create_dir(&folder).unwrap();
    worktrees.report_folder(&folder);
    let display = worktrees.display().unwrap();
    assert_eq!(display.name, "notes");
    assert_eq!(display.repository, None);

    worktrees.report_folder(Path::new("relative"));
    assert!(worktrees.display().is_none());
    worktrees.report_folder(&folder.join("missing"));
    assert!(worktrees.display().is_none());
}

#[cfg(windows)]
#[test]
fn a_report_cannot_point_to_another_computer() {
    let mut worktrees = Worktrees::new();
    worktrees.start(STARTED);
    worktrees.report_folder(Path::new(r"\\elsewhere\share\project"));
    assert!(worktrees.display().is_none());
}
