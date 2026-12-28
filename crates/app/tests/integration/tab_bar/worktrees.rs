use gpui::TestAppContext;
use omegaterm_app::application::pane_state::PaneTitle;
use omegaterm_app::tab_bar::rows::{TabBarRows, TabRow};
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::worktrees::WorktreeRequest;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{agent_event, branch_event, project_event};
use crate::support::window_tester::WindowTester;
use crate::support::worktrees::{
    agent_place_event, agent_without_place_event, main_checkout, place_in_worktree, worktree_event,
    worktree_folder,
};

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
fn the_badge_follows_the_agent_but_layout_and_removal_follow_the_shell(cx: &mut TestAppContext) {
    let mut window = window_in_a_worktree(cx);
    let pane = window.focused_pane();
    let mark = format!("tab-branch-{}", window.shown_tab().id);
    window.receive(agent_event(pane, AgentStatus::Working));
    let saved = window.shown_tab();
    let request_count = window.requests.all().len();

    window.receive(agent_place_event(pane, place_in_worktree("first")));
    assert_eq!(only_row(&window).name, "first");
    assert!(window.is_on_screen(&mark));
    window.receive(agent_place_event(pane, place_in_worktree("second")));
    let row = only_row(&window);
    assert_eq!(row.name, "second");
    assert_eq!(
        row.place_beside_the_name(),
        "zsh, second, worktree of omegaTerm"
    );
    assert!(
        window
            .accessible("Tab", "second, worktree of omegaTerm, zsh, Working")
            .is_some()
    );
    assert_eq!(rows_found_by("second", &window).len(), 1);
    assert_eq!(window.shown_tab(), saved);
    assert_eq!(window.requests.all().len(), request_count);

    window.change(|application, _| application.want_worktree_removed(pane));
    let asked = window.has_sent(|request| {
        let Request::Worktrees(WorktreeRequest::Check { worktree, .. }) = request else {
            return false;
        };
        worktree.folder == worktree_folder("quiet-otter")
    });
    assert!(asked);
}

#[gpui::test]
fn returning_to_main_hides_the_badge_and_exiting_restores_the_shell(cx: &mut TestAppContext) {
    let mut window = window_in_a_worktree(cx);
    let pane = window.focused_pane();
    let mark = format!("tab-branch-{}", window.shown_tab().id);
    window.receive(agent_event(pane, AgentStatus::Working));
    window.receive(agent_place_event(pane, main_checkout()));

    assert_eq!(only_row(&window).name, "omegaTerm");
    assert!(!window.is_on_screen(&mark));
    assert!(
        window
            .accessible("Tab", "omegaTerm, zsh, Working")
            .is_some()
    );

    window.receive(Event::Pane {
        pane,
        event: PaneEvent::AgentChanged(None),
    });
    assert_eq!(only_row(&window).name, "quiet-otter");
    assert!(window.is_on_screen(&mark));
}

#[gpui::test]
fn an_agent_without_a_place_tells_only_its_own_name(cx: &mut TestAppContext) {
    let mut window = window_in_a_worktree(cx);
    let pane = window.focused_pane();
    let mark = format!("tab-branch-{}", window.shown_tab().id);
    window.receive(branch_event(pane, "shell-branch"));
    window.receive(agent_event(pane, AgentStatus::Idle));

    window.receive(agent_without_place_event(pane));

    let row = only_row(&window);
    assert_eq!(row.name, "Claude Code");
    assert_eq!(row.subtitle, "Idle");
    assert_eq!(row.accessible_name(), "Claude Code, zsh, Idle");
    assert!(!window.is_on_screen(&mark));
    window.application.read_with(window.cx, |application, _| {
        let state = application.pane(pane).unwrap();
        let name = PaneTitle::Name("Claude Code".into());
        assert_eq!(state.text_in_a_row().title, name);
        assert_eq!(state.text_in_a_header().title, name);
        assert_eq!(state.text_in_a_header().quiet, None);
        assert_eq!(state.text_in_a_header().branch, None);
        assert_eq!(state.spoken_project(), None);
        assert_eq!(state.shell_worktree_beside_agent(), Some("quiet-otter"));
    });
}

#[gpui::test]
fn a_custom_name_stays_while_the_badge_follows_focus(cx: &mut TestAppContext) {
    let mut window = window_in_a_worktree(cx);
    let left = window.focused_pane();
    window.split_to_the_right();
    let right = window.focused_pane();
    let tab = window.shown_tab().id;
    window.change(|application, cx| {
        application.change_with(|workspace| workspace.with_renamed_tab(tab, "Checkout"), cx);
    });
    window.receive(worktree_event(right, "shell-right"));
    window.receive(agent_place_event(left, place_in_worktree("agent-left")));
    window.receive(agent_place_event(right, place_in_worktree("agent-right")));

    let row = only_row(&window);
    assert_eq!(row.name, "Checkout");
    assert_eq!(row.worktree.unwrap().name, "agent-right");
    window.change(|application, cx| application.focus_pane(left, cx));
    assert_eq!(
        only_row(&window).accessible_name(),
        "Checkout, agent-left, worktree of omegaTerm, zsh, Idle"
    );
    assert_eq!(window.shown_tab().name, "Checkout");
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
fn an_unfocused_agent_pane_shows_and_finds_its_own_worktree(cx: &mut TestAppContext) {
    let mut window = window_in_a_worktree(cx);
    let left = window.focused_pane();
    window.split_to_the_right();
    let right = window.focused_pane();
    window.receive(worktree_event(right, "other-shell"));
    let tab = window.shown_tab().id;
    window.click(&format!("unfold-{tab}"));
    window.receive(branch_event(left, "shell-branch"));
    window.receive(agent_event(left, AgentStatus::Idle));
    window.receive(agent_place_event(left, place_in_worktree("agent-left")));

    let row = only_row(&window);
    assert_eq!(row.worktree.unwrap().name, "other-shell");
    let title = PaneTitle::Worktree("agent-left".into());
    assert_eq!(row.panes[0].text.title, title);
    assert!(window.is_on_screen(&format!("row-mark-{left}")));
    let spoken = "Claude Code, agent-left, worktree of omegaTerm, zsh, Idle";
    assert!(window.accessible("Button", spoken).is_some());
    assert_eq!(rows_found_by("agent-left", &window).len(), 1);
    let header = window.application.read_with(window.cx, |application, _| {
        application.pane(left).unwrap().text_in_a_header()
    });
    assert_eq!(header.quiet.as_deref(), Some("agent-left · omegaTerm"));
    assert_eq!(header.branch, None);

    window.receive(agent_place_event(left, main_checkout()));
    let project = PaneTitle::Project("omegaTerm".into());
    assert_eq!(only_row(&window).panes[0].text.title, project);
    assert!(!window.is_on_screen(&format!("row-mark-{left}")));
    assert!(rows_found_by("agent-left", &window).is_empty());
    window.receive(Event::Pane {
        pane: left,
        event: PaneEvent::AgentChanged(None),
    });
    let original = PaneTitle::Worktree("quiet-otter".into());
    assert_eq!(only_row(&window).panes[0].text.title, original);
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
