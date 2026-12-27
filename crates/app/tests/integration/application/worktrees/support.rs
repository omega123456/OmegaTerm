use std::path::PathBuf;
use std::sync::Arc;

use gpui::TestAppContext;
use omegaterm_app::application::feedback::Feedback;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::worktrees::{
    BranchEnd, ChangedFile, CheckedWorktree, CreatedWorktree, RemovalProblem, RepositoryPlace,
    StartingPoint, WantedRemoval, WantedWorktree, WorktreeContents, WorktreeEntry, WorktreeEvent,
    WorktreeListRound, WorktreeOverview, WorktreeRequest, WorktreeState,
};

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::home;
use crate::support::window_tester::WindowTester;
pub use crate::support::worktrees::{
    main_checkout, main_folder, place_in_worktree, repository_event, worktree_folder,
};

pub const SUGGESTED_NAME: &str = "quiet-otter";
pub const MAIN_BUTTON: &str = "make-worktree";

pub fn worktree(name: &str) -> WorktreeEntry {
    WorktreeEntry {
        folder: worktree_folder(name),
        branch: Some(name.into()),
        is_main: false,
        lock: None,
        is_folder_missing: false,
    }
}

pub fn another_checkout() -> RepositoryPlace {
    let folder = main_folder().with_file_name("OtherProject");
    RepositoryPlace {
        project: "OtherProject".into(),
        main_folder: folder.clone(),
        folder,
        worktree: None,
    }
}

pub fn another_worktree(name: &str) -> WorktreeEntry {
    WorktreeEntry {
        folder: worktree_folder(name).with_file_name(format!("other-{name}")),
        ..worktree(name)
    }
}

pub fn overview() -> WorktreeOverview {
    let names = |names: &[&str]| names.iter().map(|name| (*name).into()).collect();
    WorktreeOverview {
        place: main_checkout(),
        start: StartingPoint {
            name: "main".into(),
            commit: "0123456".into(),
            changed_files: Some(3),
        },
        worktrees: vec![
            WorktreeEntry {
                folder: main_folder(),
                is_main: true,
                ..worktree("main")
            },
            worktree("command-alerts"),
            WorktreeEntry {
                is_folder_missing: true,
                ..worktree("old-experiment")
            },
        ],
        local_branches: names(&["main", "command-alerts", "old-experiment", "fix-scroll"]),
        remote_branches: names(&["main", "windows-arm"]),
        new_folders_in: home().join(".worktrees").join("omegaTerm"),
        taken_folder_names: names(&["command-alerts", "taken"]),
        suggested_name: SUGGESTED_NAME.into(),
    }
}

pub fn window_in_a_repository(cx: &mut TestAppContext) -> WindowTester<'_> {
    window_with(SampleSetup::default(), cx)
}

pub fn window_with(setup: SampleSetup, cx: &mut TestAppContext) -> WindowTester<'_> {
    let mut window = WindowTester::open(setup, cx);
    let pane = window.focused_pane();
    window.receive(repository_event(pane, main_checkout()));
    window
}

pub fn choose_in_tab_menu(window: &mut WindowTester<'_>, item: &str) {
    let tab = window.shown_tab().id;
    window.right_click(&format!("tab-{}", tab.number()));
    window.choose_in_menu(item);
}

pub fn choose_in_new_tab_menu(window: &mut WindowTester<'_>, item: &str) {
    window.click("new-tab-menu");
    window.choose_in_menu(item);
}

pub fn open_dialog(window: &mut WindowTester<'_>) {
    choose_in_new_tab_menu(window, "New worktree");
    answer_with(window, overview());
}

pub fn answer_with(window: &mut WindowTester<'_>, overview: WorktreeOverview) {
    let event = WorktreeEvent::OverviewRead(Arc::new(overview));
    window.receive(Event::Worktrees(event));
}

pub fn type_name(window: &mut WindowTester<'_>, name: &str) {
    window.type_instead(name);
}

pub fn has_asked_for(window: &WindowTester<'_>, wanted: &WorktreeRequest) -> bool {
    window.has_sent(|request| matches!(request, Request::Worktrees(asked) if asked == wanted))
}

pub fn latest_list_request(window: &WindowTester<'_>) -> WorktreeRequest {
    window
        .requests
        .all()
        .into_iter()
        .rev()
        .find_map(|request| match request {
            Request::Worktrees(asked @ WorktreeRequest::ReadListsFor { .. }) => Some(asked),
            _ => None,
        })
        .unwrap()
}

pub fn list_round(window: &WindowTester<'_>) -> WorktreeListRound {
    let WorktreeRequest::ReadListsFor { round, .. } = latest_list_request(window) else {
        unreachable!();
    };
    round
}

pub fn answer_list(window: &mut WindowTester<'_>, answer: WorktreeEvent) {
    window.receive(Event::WorktreeListAnswer {
        round: list_round(window),
        answer,
    });
}

pub fn wanted_worktree(window: &WindowTester<'_>) -> Option<WantedWorktree> {
    let requests = window.requests.all().into_iter().rev();
    requests
        .filter_map(|request| match request {
            Request::Worktrees(WorktreeRequest::Create(wanted)) => Some(wanted),
            _ => None,
        })
        .next()
}

pub fn finish_creation(window: &mut WindowTester<'_>, folder: PathBuf) {
    let created = WorktreeEvent::Created {
        wanted: wanted_worktree(window).unwrap(),
        worktree: CreatedWorktree {
            folder,
            has_hook_failed: false,
        },
    };
    window.receive(Event::Worktrees(created));
}

pub fn window_in_a_worktree<'app>(name: &str, cx: &'app mut TestAppContext) -> WindowTester<'app> {
    let mut window = window_in_a_repository(cx);
    enter_worktree(&mut window, name);
    window
}

pub fn enter_worktree(window: &mut WindowTester<'_>, name: &str) {
    let pane = window.focused_pane();
    window.receive(repository_event(pane, place_in_worktree(name)));
}

pub fn check_shows(window: &mut WindowTester<'_>, name: &str, state: WorktreeState) {
    let checked = CheckedWorktree {
        worktree: worktree(name),
        state,
    };
    window.receive(Event::Worktrees(WorktreeEvent::Checked(checked)));
}

pub fn clean() -> WorktreeContents {
    WorktreeContents {
        main_name: "main".into(),
        ..WorktreeContents::default()
    }
}

pub fn with_changes() -> WorktreeContents {
    let file = |path: &str, is_new| ChangedFile {
        path: path.into(),
        is_new,
    };
    WorktreeContents {
        changed_files: vec![file("src/tab_bar.rs", false), file("notes.md", true)],
        ..clean()
    }
}

pub fn wanted_removal(window: &WindowTester<'_>) -> Option<WantedRemoval> {
    let requests = window.requests.all().into_iter().rev();
    requests
        .filter_map(|request| match request {
            Request::Worktrees(WorktreeRequest::Remove(wanted)) => Some(wanted),
            _ => None,
        })
        .next()
}

pub fn finish_removal(window: &mut WindowTester<'_>, branch: BranchEnd) {
    let wanted = wanted_removal(window).unwrap();
    let removed = WorktreeEvent::Removed { wanted, branch };
    window.receive(Event::Worktrees(removed));
}

pub fn refuse_removal(window: &mut WindowTester<'_>, problem: RemovalProblem) {
    let wanted = wanted_removal(window).unwrap();
    let not_removed = WorktreeEvent::NotRemoved { wanted, problem };
    window.receive(Event::Worktrees(not_removed));
}

pub fn note_of(window: &WindowTester<'_>) -> Option<String> {
    window.application.read_with(window.cx, |application, _| {
        application.feedback().map(Feedback::text)
    })
}
