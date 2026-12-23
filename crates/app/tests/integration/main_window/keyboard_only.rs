use gpui::TestAppContext;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::agents::AgentStatus;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::agent_event;
use crate::support::window_tester::WindowTester;

#[gpui::test]
fn the_keyboard_leaves_a_pane_and_comes_back(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.change(Application::open_default_tab);
    assert!(window.has_keyboard_on("Terminal"));

    window.press("cmd-f6");
    assert_eq!(window.element_with_keyboard().unwrap().role(), "Tab");
    window.press("up enter");

    let first_tab = window.workspace().layout().tabs[0].id;
    assert_eq!(window.shown_tab().id, first_tab);
    assert!(window.has_keyboard_on("Terminal"));
}

#[gpui::test]
fn every_button_can_be_reached_and_pressed_without_a_mouse(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.split_to_the_right();
    window.press("cmd-f6");
    for label in [
        "More for Terminal",
        "Show panes of Terminal",
        "Resize the tab bar",
        "Resize panes",
        "Zoom (Cmd+Shift+Enter)",
        "More for this pane",
        "Shrink or open the tab bar (Cmd+B)",
        "Settings (Cmd+,)",
        "Filter tabs",
        "Notifications (Cmd+I)",
        "New terminal (Cmd+T)",
    ] {
        window.go_to_with_tab_key(label);
    }

    window.press("enter");

    assert_eq!(window.tab_names().len(), 2);
}

#[gpui::test]
fn a_menu_opens_from_its_button_and_the_question_is_answered_by_keyboard(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    window.receive(agent_event(pane, AgentStatus::Done));
    window.press("cmd-f6");
    window.go_to_with_tab_key("More for Terminal");
    window.press("enter");
    window.choose_in_menu("Close tab");
    let question = "Close \"Terminal\" and stop 1 agent?";
    assert!(window.accessible("AlertDialog", question).is_some());

    window.go_to_with_tab_key("Close and stop");
    window.press("enter");

    assert_ne!(window.focused_pane(), pane);
    assert!(window.has_keyboard_on("Terminal"));
}

#[gpui::test]
fn escape_returns_from_the_tab_bar_to_the_pane(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);

    for label in ["Terminal, Idle", "Filter tabs"] {
        window.press("cmd-f6");
        window.go_to_with_tab_key(label);
        window.press("escape");
        assert!(window.has_keyboard_on("Terminal"), "from {label}");
    }
}
