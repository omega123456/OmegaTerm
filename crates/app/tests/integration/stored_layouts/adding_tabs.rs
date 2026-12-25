use gpui::TestAppContext;
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::requests::Request;

use crate::support::sample_events::agent_event;
use crate::support::window_tester::WindowTester;

use super::support::{layout_with_tabs, open_row, saved, window_with_layouts};

fn window_with_added_tabs(cx: &mut TestAppContext) -> WindowTester<'_> {
    let review = saved("review", layout_with_tabs(&["server", "client"]));
    let mut window = window_with_layouts(vec![review], cx);
    let agent = window.focused_pane();
    window.receive(agent_event(agent, AgentStatus::Working));
    window.click("show_layouts");
    open_row(&mut window, "review");
    window.click("add-layout-tabs");
    window
}

#[gpui::test]
fn added_tabs_stop_nothing_and_need_no_question(cx: &mut TestAppContext) {
    let mut window = window_with_added_tabs(cx);

    assert_eq!(window.workspace().layout().tabs.len(), 3);
    assert_eq!(window.shown_tab().name, "server");
    assert!(!window.has_sent(|request| matches!(request, Request::ClosePane(_))));
    assert!(window.accessible("Status", "2 tabs added").is_some());
}

#[gpui::test]
fn added_tabs_can_be_undone(cx: &mut TestAppContext) {
    let mut window = window_with_added_tabs(cx);

    window.click("undo-layout-change");

    assert_eq!(window.workspace().layout().tabs.len(), 1);
}

#[gpui::test]
fn undoing_asks_when_an_agent_was_started_in_an_added_tab(cx: &mut TestAppContext) {
    let mut window = window_with_added_tabs(cx);
    let added_pane = window.focused_pane();
    window.receive(agent_event(added_pane, AgentStatus::Working));

    window.click("undo-layout-change");
    let question = "Close 2 tabs and stop 1 agent?";
    assert!(window.accessible("AlertDialog", question).is_some());
    window.click("Close and stop");

    assert_eq!(window.workspace().layout().tabs.len(), 1);
}
