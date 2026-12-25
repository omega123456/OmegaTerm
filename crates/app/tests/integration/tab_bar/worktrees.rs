use gpui::TestAppContext;
use omegaterm_app::tab_bar::rows::{TabBarRows, TabRow};
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::events::{Event, PaneEvent};

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{agent_event, project_event};
use crate::support::window_tester::WindowTester;
use crate::support::worktrees::worktree_event;

fn window_in_a_worktree(cx: &mut TestAppContext) -> WindowTester<'_> {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    window.receive(worktree_event(pane, "quiet-otter"));
    window.receive(project_event(pane, "omegaTerm"));
    window
}

fn rows_found_by(filter: &str, window: &WindowTester<'_>) -> Vec<TabRow> {
    let rows = window.application.read_with(window.cx, |application, _| {
        TabBarRows::new(application, filter)
    });
    rows.loose_tabs
}

fn only_row(window: &WindowTester<'_>) -> TabRow {
    rows_found_by("", window).pop().unwrap()
}

#[gpui::test]
fn an_idle_tab_tells_whose_worktree_it_is(cx: &mut TestAppContext) {
    let mut window = window_in_a_worktree(cx);
    let mark = format!("tab-branch-{}", window.shown_tab().id);

    let row = only_row(&window);
    assert_eq!(row.name, "quiet-otter");
    assert_eq!(row.subtitle, "Worktree of omegaTerm");
    assert!(window.is_on_screen(&mark));

    let pane = window.focused_pane();
    window.receive(Event::Pane {
        pane,
        event: PaneEvent::RepositoryChanged(None),
    });
    assert!(!window.is_on_screen(&mark));
    assert_ne!(only_row(&window).subtitle, "Worktree of omegaTerm");
}

#[gpui::test]
fn a_working_agent_takes_the_second_line_and_the_name_still_tells(cx: &mut TestAppContext) {
    let mut window = window_in_a_worktree(cx);
    let pane = window.focused_pane();
    window.receive(agent_event(pane, AgentStatus::Working));

    let row = only_row(&window);

    assert!(row.subtitle.starts_with("Working"));
    let spoken = "quiet-otter, worktree of omegaTerm, zsh, Working";
    assert_eq!(row.accessible_name(), spoken);
    let beside_the_name = "zsh, quiet-otter, worktree of omegaTerm";
    assert_eq!(row.place_beside_the_name(), beside_the_name);
}

#[gpui::test]
fn a_renamed_tab_keeps_the_mark_and_tells_its_worktree(cx: &mut TestAppContext) {
    let mut window = window_in_a_worktree(cx);
    let tab = window.shown_tab().id;
    window.change(|application, cx| {
        application.change_with(|workspace| workspace.with_renamed_tab(tab, "Checkout"), cx);
    });

    let spoken = "Checkout, quiet-otter, worktree of omegaTerm, zsh, Idle";
    assert_eq!(only_row(&window).accessible_name(), spoken);
    assert!(window.is_on_screen(&format!("tab-branch-{tab}")));
    assert_eq!(rows_found_by("otter", &window).len(), 1);
}

#[gpui::test]
fn each_pane_row_tells_its_own_worktree(cx: &mut TestAppContext) {
    let mut window = window_in_a_worktree(cx);
    let left = window.focused_pane();
    window.split_to_the_right();
    let right = window.focused_pane();
    window.receive(worktree_event(right, "amber-finch"));
    let tab = window.shown_tab().id;
    window.click(&format!("unfold-{tab}"));

    for pane in [left, right] {
        assert!(window.is_on_screen(&format!("row-mark-{pane}")));
    }
    for worktree in ["quiet-otter", "amber-finch"] {
        let name = format!("zsh, {worktree}, worktree of omegaTerm, Idle");
        assert!(window.accessible("Button", &name).is_some(), "{name}");
    }
}
