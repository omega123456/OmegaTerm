use std::path::PathBuf;
use std::time::Duration;

use gpui::{Pixels, Size, TestAppContext, px, size};
use omegaterm_app::tab_bar::rows::{TabBarRows, TabRow};
use omegaterm_app::window::picture::{Picture, PictureKind};
use omegaterm_engine::contract::agents::{AgentStatus, Percentage, Progress, ProgressKind};
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::layout::TabIcon;
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{
    agent_event, claude, codex, event_of_agent, home, running_event,
};
use crate::support::window_tester::WindowTester;

const ROOM_FOR_MANY_PANES: Size<Pixels> = size(px(10_000.0), px(760.0));
const LONGER_THAN_A_TOOLTIP_WAITS: Duration = Duration::from_secs(2);

fn only_row(window: &WindowTester<'_>) -> TabRow {
    let rows = window
        .application
        .read_with(window.cx, |application, _| TabBarRows::new(application, ""));
    rows.loose_tabs[0].clone()
}

const fn from_pane(pane: PaneId, event: PaneEvent) -> Event {
    Event::Pane { pane, event }
}

#[gpui::test]
fn an_idle_tab_shows_its_folder_and_branch(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    window.receive(from_pane(
        pane,
        PaneEvent::FolderChanged(home().join("code")),
    ));
    window.receive(from_pane(
        pane,
        PaneEvent::BranchChanged(Some("main".into())),
    ));

    let row = only_row(&window);

    let folder: PathBuf = ["~", "code"].iter().collect();
    assert_eq!(row.subtitle, format!("{} · main", folder.display()));
    assert_eq!(row.picture, Picture::of_shell(&ShellId::Zsh));
}

#[gpui::test]
fn a_running_command_shows_its_name_percentage_and_time(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    window.receive(running_event(pane, "cargo build"));
    window.receive(from_pane(
        pane,
        PaneEvent::ProgressChanged(Some(Progress {
            kind: ProgressKind::Normal,
            percentage: Some(Percentage::limited(66)),
        })),
    ));

    assert_eq!(only_row(&window).subtitle, "cargo build · 66% · 1m 47s");
}

#[gpui::test]
fn a_tab_with_several_panes_shows_the_most_urgent_one(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let first_pane = window.focused_pane();
    window.split_to_the_right();
    assert_eq!(only_row(&window).subtitle, "2 panes");

    let second_pane = window.focused_pane();
    window.receive(running_event(first_pane, "pnpm dev"));
    window.receive(agent_event(second_pane, AgentStatus::NeedsYou));

    let row = only_row(&window);
    assert_eq!(row.subtitle, "Claude Code: Needs you · 1m 47s");
    assert_eq!(row.mark.status, AgentStatus::NeedsYou);
    assert!(matches!(row.picture.kind, PictureKind::Agent(_)));
}

fn window_with_a_collapsed_pane_list(cx: &mut TestAppContext) -> WindowTester<'_> {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.split_to_the_right();
    let tab = window.shown_tab().id;
    window.click(&format!("tab-{tab}"));
    assert!(!window.shown_tab().lists_panes);
    window
}

#[gpui::test]
fn adding_a_third_pane_keeps_the_list_collapsed(cx: &mut TestAppContext) {
    const THREE_PANES: usize = 3;
    let mut window = window_with_a_collapsed_pane_list(cx);

    window.split_to_the_right();

    assert_eq!(window.shown_tab().splits.pane_ids().len(), THREE_PANES);
    let added = window.focused_pane();
    assert!(!window.is_on_screen(&format!("pane-row-{added}")));
}

#[gpui::test]
fn splitting_again_after_closing_a_pane_expands_the_collapsed_list(cx: &mut TestAppContext) {
    let mut window = window_with_a_collapsed_pane_list(cx);

    window.press_shortcut(ShortcutAction::ClosePane);
    assert_eq!(window.shown_tab().splits.pane_ids().len(), 1);
    window.split_to_the_right();

    let added = window.focused_pane();
    assert!(window.is_on_screen(&format!("pane-row-{added}")));
}

#[gpui::test]
fn the_panes_of_a_tab_are_listed_and_a_click_goes_to_one(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let first_pane = window.focused_pane();
    window.split_to_the_right();
    let tab = window.shown_tab().id;

    assert!(window.is_on_screen(&format!("tab-picture-{tab}")));
    for pane in window.shown_tab().splits.pane_ids() {
        assert!(window.is_on_screen(&format!("pane-row-{pane}")));
        assert!(!window.is_on_screen(&format!("row-picture-{pane}")));
    }
    window.click(&format!("pane-row-{first_pane}"));

    assert_eq!(window.focused_pane(), first_pane);
}

#[gpui::test]
fn the_waiting_bar_counts_agents_that_need_an_answer(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let first_pane = window.focused_pane();
    window.split_to_the_right();
    let second_pane = window.focused_pane();

    window.receive(agent_event(first_pane, AgentStatus::NeedsYou));
    assert!(window.accessible("Button", "1 agent needs you").is_some());
    window.receive(agent_event(second_pane, AgentStatus::NeedsYou));
    assert!(window.accessible("Button", "2 agents need you").is_some());
}

fn split_into(count: usize, window: &mut WindowTester<'_>) -> Vec<PaneId> {
    window.cx.simulate_resize(ROOM_FOR_MANY_PANES);
    window.cx.run_until_parked();
    for _ in 1..count {
        window.split_to_the_right();
    }
    let panes = window.shown_tab().splits.pane_ids();
    assert_eq!(panes.len(), count);
    panes
}

fn names_of_agents_beside(row: &TabRow) -> Vec<&str> {
    row.agents_beside
        .iter()
        .map(|agent| agent.name.as_str())
        .collect()
}

#[gpui::test]
fn each_other_kind_of_agent_is_beside_the_name_once(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let panes = split_into(5, &mut window);
    for pane in &panes[..3] {
        window.receive(agent_event(*pane, AgentStatus::Working));
    }
    window.receive(event_of_agent(codex(), panes[3], AgentStatus::Working));

    let row = only_row(&window);

    assert!(row.picture.shows_agent(&claude().id));
    assert_eq!(names_of_agents_beside(&row), ["Codex"]);
}

#[gpui::test]
fn many_panes_of_one_agent_are_one_logo_beside_an_own_icon(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let panes = split_into(6, &mut window);
    for pane in panes {
        window.receive(agent_event(pane, AgentStatus::Working));
    }
    let tab = window.shown_tab().id;
    window.change(|application, cx| {
        application.change_with(
            |workspace| workspace.with_tab_icon(tab, Some(TabIcon::Wrench)),
            cx,
        );
    });

    let row = only_row(&window);

    assert_eq!(row.picture.kind, PictureKind::Icon(TabIcon::Wrench));
    assert_eq!(names_of_agents_beside(&row), ["Claude Code"]);
}

#[gpui::test]
fn a_shell_is_never_beside_the_name(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.split_to_the_right();
    assert!(only_row(&window).agents_beside.is_empty());

    let pane = window.focused_pane();
    window.receive(agent_event(pane, AgentStatus::Working));

    assert!(only_row(&window).agents_beside.is_empty());
}

#[gpui::test]
fn the_logos_beside_a_name_need_a_wide_enough_tab_bar(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.split_to_the_right();
    let panes = window.shown_tab().splits.pane_ids();
    window.receive(agent_event(panes[0], AgentStatus::Working));
    window.receive(event_of_agent(codex(), panes[1], AgentStatus::Working));
    let logo = "agent-beside-codex";

    for (width, is_shown) in [(219.0, false), (220.0, true)] {
        window.change(|application, cx| {
            application.change_with(|workspace| workspace.with_tab_bar_width(width), cx);
        });
        assert_eq!(window.is_on_screen(logo), is_shown, "at {width}");
    }
}

#[gpui::test]
fn a_tab_says_which_shell_it_runs_unless_its_name_says_it(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let tab = window.shown_tab().id;
    assert_eq!(only_row(&window).accessible_name(), "~, zsh, Idle");

    window.change(|application, cx| {
        application.change_with(|workspace| workspace.with_renamed_tab(tab, "zsh"), cx);
    });

    assert_eq!(only_row(&window).accessible_name(), "zsh, Idle");
}

#[gpui::test]
fn the_rows_of_busy_panes_say_their_shell_too(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let with_agent = window.focused_pane();
    window.split_to_the_right();
    let with_command = window.focused_pane();
    window.receive(agent_event(with_agent, AgentStatus::Working));
    window.receive(running_event(with_command, "make"));

    for name in ["Claude Code, ~, zsh, Working", "make, ~, zsh, Working"] {
        assert!(window.accessible("Button", name).is_some(), "{name}");
    }
}

#[gpui::test]
fn pointing_at_the_picture_of_a_tab_tells_its_shell(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let tab = window.shown_tab().id;
    let picture = window.place_of(&format!("tab-picture-{tab}")).center();

    window.move_pointer_to(picture);
    window.let_time_pass(LONGER_THAN_A_TOOLTIP_WAITS);

    let elements = window.accessible_elements();
    assert!(elements.iter().any(|element| element.role() == "Tooltip"));
}
