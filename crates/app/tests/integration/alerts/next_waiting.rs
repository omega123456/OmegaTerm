use gpui::TestAppContext;
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::notices::NoticeKind;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{agent_event, notice_event};
use crate::support::window_tester::WindowTester;

#[gpui::test]
fn the_shortcut_goes_from_one_waiting_agent_to_the_next(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let first = window.focused_pane();
    window.split_to_the_right();
    let second = window.focused_pane();
    window.change(|application, cx| application.open_default_tab(cx));
    for pane in [first, second] {
        window.receive(agent_event(pane, AgentStatus::NeedsYou));
    }

    window.press_shortcut(ShortcutAction::NextWaiting);
    assert_eq!(window.focused_pane(), first);
    window.press_shortcut(ShortcutAction::NextWaiting);
    assert_eq!(window.focused_pane(), second);
    window.press_shortcut(ShortcutAction::NextWaiting);
    assert_eq!(window.focused_pane(), first);
}

#[gpui::test]
fn without_a_waiting_agent_it_goes_to_the_newest_unread_notice(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let finished = window.focused_pane();
    window.change(|application, cx| application.open_default_tab(cx));
    window.receive(notice_event(finished, NoticeKind::Done));

    window.press_shortcut(ShortcutAction::NextWaiting);

    assert_eq!(window.focused_pane(), finished);
}

#[gpui::test]
fn it_says_when_nobody_waits(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);

    window.press_shortcut(ShortcutAction::NextWaiting);

    let note = window.accessible("Status", "No agent is waiting for you");
    assert!(note.is_some());
}

#[gpui::test]
fn the_waiting_bar_does_the_same(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let waiting = window.focused_pane();
    window.change(|application, cx| application.open_default_tab(cx));
    window.receive(agent_event(waiting, AgentStatus::NeedsYou));

    window.go_to_with_tab_key_from_tab_bar("1 agent needs you");
    window.press("enter");

    assert_eq!(window.focused_pane(), waiting);
}
