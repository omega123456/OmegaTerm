use std::path::PathBuf;
use std::sync::Arc;

use gpui::TestAppContext;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::worktrees::{
    CreatedWorktree, RepositoryPlace, StartingPoint, WantedWorktree, WorktreeEntry, WorktreeEvent,
    WorktreeOverview, WorktreeRequest,
};

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::home;
use crate::support::window_tester::WindowTester;

pub const SUGGESTED_NAME: &str = "quiet-otter";
pub const MAIN_BUTTON: &str = "make-worktree";

pub fn main_folder() -> PathBuf {
    home().join("code").join("omegaTerm")
}

pub fn worktree_folder(name: &str) -> PathBuf {
    home().join("worktrees").join("omegaTerm").join(name)
}

pub fn main_checkout() -> RepositoryPlace {
    RepositoryPlace {
        project: "omegaTerm".into(),
        main_folder: main_folder(),
        folder: main_folder(),
        worktree: None,
    }
}

pub fn place_in_worktree(name: &str) -> RepositoryPlace {
    RepositoryPlace {
        folder: worktree_folder(name),
        worktree: Some(name.into()),
        ..main_checkout()
    }
}

pub fn worktree(name: &str) -> WorktreeEntry {
    WorktreeEntry {
        folder: worktree_folder(name),
        branch: Some(name.into()),
        is_main: false,
        lock: None,
        is_folder_missing: false,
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
        new_folders_in: home().join("worktrees").join("omegaTerm"),
        taken_folder_names: names(&["command-alerts", "taken"]),
        suggested_name: SUGGESTED_NAME.into(),
    }
}

pub fn repository_event(pane: PaneId, place: RepositoryPlace) -> Event {
    Event::Pane {
        pane,
        event: PaneEvent::RepositoryChanged(Some(place)),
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
