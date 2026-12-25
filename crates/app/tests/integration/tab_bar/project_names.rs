use std::fs;
use std::path::PathBuf;

use gpui::TestAppContext;
use omegaterm_app::application::state::Application;
use omegaterm_app::tab_bar::rows::{TabBarRows, TabRow};
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::layout::{Layout, NameOrigin};
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::shells::{Platform, ShellId};
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::contract::worktrees::RepositoryPlace;
use tempfile::TempDir;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{agent_event, project_event};
use crate::support::window_tester::WindowTester;

fn worktree_event(pane: PaneId, worktree: &str) -> Event {
    let main_folder = PathBuf::from("/code/omegaTerm");
    Event::Pane {
        pane,
        event: PaneEvent::RepositoryChanged(Some(RepositoryPlace {
            project: "omegaTerm".into(),
            folder: PathBuf::from("/worktrees/omegaTerm").join(worktree),
            main_folder,
            worktree: Some(worktree.into()),
        })),
    }
}

fn rows_found_by(filter: &str, window: &WindowTester<'_>) -> Vec<TabRow> {
    let rows = window.application.read_with(window.cx, |application, _| {
        TabBarRows::new(application, filter)
    });
    rows.loose_tabs
}

fn window_with_two_projects(cx: &mut TestAppContext) -> WindowTester<'_> {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let left = window.focused_pane();
    window.receive(project_event(left, "omegaTerm"));
    window.split_to_the_right();
    let right = window.focused_pane();
    window.receive(project_event(right, "AxoPane"));
    window
}

fn last_saved_layout(window: &WindowTester<'_>) -> Layout {
    let requests = window.requests.all().into_iter().rev();
    requests
        .filter_map(|request| match request {
            Request::SaveLayout(layout) => Some(layout),
            _ => None,
        })
        .next()
        .unwrap()
}

fn left_pane(window: &WindowTester<'_>) -> PaneId {
    window.shown_tab().splits.pane_ids()[0]
}

#[gpui::test]
fn a_tab_is_named_after_the_project_of_its_focused_pane(cx: &mut TestAppContext) {
    let mut window = window_with_two_projects(cx);
    assert_eq!(window.tab_names(), ["AxoPane"]);

    let left = left_pane(&window);
    window.change(|application, cx| application.focus_pane(left, cx));
    assert_eq!(window.tab_names(), ["omegaTerm"]);

    window.receive(project_event(left, "shop"));
    assert_eq!(window.tab_names(), ["shop"]);
}

#[gpui::test]
fn a_tab_in_a_worktree_is_named_after_its_branch(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();

    window.receive(worktree_event(pane, "quiet-otter"));
    window.receive(project_event(pane, "omegaTerm"));
    assert_eq!(window.tab_names(), ["quiet-otter"]);

    window.receive(Event::Pane {
        pane,
        event: PaneEvent::RepositoryChanged(None),
    });
    assert_eq!(window.tab_names(), ["omegaTerm"]);
}

#[gpui::test]
fn a_project_change_in_another_pane_leaves_the_name(cx: &mut TestAppContext) {
    let mut window = window_with_two_projects(cx);
    let left = left_pane(&window);

    window.receive(project_event(left, "shop"));

    assert_eq!(window.tab_names(), ["AxoPane"]);
}

#[gpui::test]
fn closing_the_focused_pane_names_the_tab_after_the_other_one(cx: &mut TestAppContext) {
    let mut window = window_with_two_projects(cx);

    window.press_shortcut(ShortcutAction::ClosePane);

    assert_eq!(window.tab_names(), ["omegaTerm"]);
}

#[gpui::test]
fn the_automatic_name_shows_wherever_the_tab_is_named(cx: &mut TestAppContext) {
    let mut window = window_with_two_projects(cx);
    let pane = window.focused_pane();
    window.receive(agent_event(pane, AgentStatus::Working));

    assert!(window.accessible("Tab", "AxoPane, zsh, Working").is_some());
    assert!(window.accessible("Button", "More for AxoPane").is_some());
    let unfold = "Show panes of AxoPane";
    assert!(window.accessible("Button", unfold).is_some());
    window.press_shortcut(ShortcutAction::CloseTab);
    let question = "Close \"AxoPane\" and stop 1 agent?";
    assert!(window.accessible("AlertDialog", question).is_some());
}

#[gpui::test]
fn the_engine_learns_the_automatic_name_for_its_notices(cx: &mut TestAppContext) {
    let window = window_with_two_projects(cx);

    let saved = last_saved_layout(&window);

    assert_eq!(saved.tabs[0].name, "AxoPane");
    assert_eq!(saved.tabs[0].name_origin, Some(NameOrigin::Automatic));
}

#[gpui::test]
fn the_filter_finds_a_tab_by_the_project_of_any_pane(cx: &mut TestAppContext) {
    let mut window = window_with_two_projects(cx);
    let tab = window.shown_tab().id;
    window.change(|application, cx| {
        application.change_with(|workspace| workspace.with_renamed_tab(tab, "Work"), cx);
    });

    for text in ["work", "omegaterm", "axopane"] {
        assert_eq!(rows_found_by(text, &window).len(), 1, "{text}");
    }
    assert!(rows_found_by("shop", &window).is_empty());
}

#[gpui::test]
fn a_duplicated_tab_is_named_after_its_project_too(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    window.receive(project_event(pane, "omegaTerm"));

    window.press_shortcut(ShortcutAction::DuplicateTab);
    let copy = window.focused_pane();
    window.receive(project_event(copy, "AxoPane"));

    assert_eq!(window.tab_names(), ["omegaTerm", "AxoPane"]);
}

#[gpui::test]
fn a_copied_tab_shows_the_name_of_its_folder_before_git_is_read(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    assert_eq!(window.tab_names(), ["~"]);
    let files = TempDir::new().unwrap();
    let folder = files.path().join("shop");
    fs::create_dir(&folder).unwrap();
    window.receive(Event::Pane {
        pane,
        event: PaneEvent::FolderChanged(folder),
    });

    window.press_shortcut(ShortcutAction::DuplicateTab);

    assert_eq!(window.tab_names(), ["~", "shop"]);
}

#[gpui::test]
fn a_shell_that_never_tells_its_folder_gives_its_own_name(cx: &mut TestAppContext) {
    let setup = SampleSetup {
        platform: Platform::Windows,
        ..SampleSetup::default()
    };
    let mut window = WindowTester::open(setup, cx);

    for shell in [
        ShellId::Cmd,
        ShellId::GitBash,
        ShellId::Wsl("Ubuntu".into()),
    ] {
        window.change(|application, cx| application.open_tab(&shell, cx));
    }

    let expected = ["~", "~", "Git Bash", "Ubuntu (WSL)"];
    assert_eq!(window.tab_names(), expected);
    let linux_pane = window.focused_pane();
    window.receive(project_event(linux_pane, "shop"));
    assert_eq!(window.shown_tab().name, "shop");
}

#[gpui::test]
fn the_rows_of_the_panes_name_their_projects(cx: &mut TestAppContext) {
    let mut window = window_with_two_projects(cx);
    let tab = window.shown_tab().id;

    window.click(&format!("unfold-{tab}"));

    for name in ["zsh, omegaTerm, Idle", "zsh, AxoPane, Idle"] {
        assert!(window.accessible("Button", name).is_some(), "{name}");
    }
}

#[gpui::test]
fn a_shown_tab_bar_of_icons_still_names_its_tabs(cx: &mut TestAppContext) {
    let mut window = window_with_two_projects(cx);

    window.change(Application::switch_tab_bar);

    assert!(window.accessible("Tab", "AxoPane, zsh, Idle").is_some());
}
