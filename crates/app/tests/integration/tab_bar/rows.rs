use std::path::PathBuf;

use gpui::TestAppContext;
use omegaterm_app::tab_bar::rows::{TabBarRows, TabPicture, TabRow};
use omegaterm_engine::contract::agents::{AgentStatus, Percentage, Progress, ProgressKind};
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::layout::TabIcon;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{agent_event, home, running_event};
use crate::support::window_tester::WindowTester;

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
    assert_eq!(row.picture, TabPicture::Icon(TabIcon::Prompt));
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
    assert!(matches!(row.picture, TabPicture::Agent(_)));
}

#[gpui::test]
fn the_panes_of_a_tab_are_listed_and_a_click_goes_to_one(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let first_pane = window.focused_pane();
    window.split_to_the_right();
    let tab = window.shown_tab().id;

    window.click(&format!("unfold-{tab}"));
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
