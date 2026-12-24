use gpui::TestAppContext;
use omegaterm_app::application::events::ApplicationEvent;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::settings::{SettingChange, SettingsRequest};
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{agent_event, running_event};
use crate::support::window_tester::WindowTester;

const QUIT_QUESTION: &str = "Quit omegaTerm and stop 2 agents and 1 command?";

fn window_with_two_agents_and_a_command(cx: &mut TestAppContext) -> WindowTester<'_> {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let command_pane = window.focused_pane();
    window.split_to_the_right();
    let working_pane = window.focused_pane();
    window.change(Application::open_default_tab);
    let idle_pane = window.focused_pane();
    window.receive(running_event(command_pane, "cargo build"));
    window.receive(agent_event(working_pane, AgentStatus::Working));
    window.receive(agent_event(idle_pane, AgentStatus::Idle));
    window
}

#[gpui::test]
fn quitting_lists_everything_that_stops(cx: &mut TestAppContext) {
    let mut window = window_with_two_agents_and_a_command(cx);

    window.change(Application::quit_when_agreed);

    let stopped = window.application.read_with(window.cx, |application, _| {
        application.question().unwrap().stopped.clone()
    });
    let names: Vec<_> = stopped
        .iter()
        .map(|program| (program.name.as_str(), program.status))
        .collect();
    assert_eq!(
        names,
        [
            ("cargo build", AgentStatus::Working),
            ("Claude Code", AgentStatus::Working),
            ("Claude Code", AgentStatus::Idle),
        ]
    );
    assert!(window.accessible("AlertDialog", QUIT_QUESTION).is_some());
}

#[gpui::test]
fn escape_cancels_quitting_and_changes_nothing(cx: &mut TestAppContext) {
    let mut window = window_with_two_agents_and_a_command(cx);
    let before = window.workspace();

    window.change(Application::quit_when_agreed);
    window.press("escape");

    assert_eq!(window.workspace(), before);
    assert!(window.accessible("AlertDialog", QUIT_QUESTION).is_none());
    assert!(window.has_keyboard_on("Terminal"));
    assert!(!window.has_sent(|request| *request == Request::StopAllPanes));
}

#[gpui::test]
fn confirming_stops_every_pane_before_the_app_ends(cx: &mut TestAppContext) {
    let mut window = window_with_two_agents_and_a_command(cx);

    window.change(Application::quit_when_agreed);
    window.click("Quit and stop");
    assert!(window.has_sent(|request| *request == Request::StopAllPanes));
    assert!(!window.events().contains(&ApplicationEvent::ReadyToQuit));

    window.receive(Event::AllPanesStopped);
    assert!(window.events().contains(&ApplicationEvent::ReadyToQuit));
}

#[gpui::test]
fn closing_again_while_the_app_is_quitting_changes_nothing(cx: &mut TestAppContext) {
    let mut window = window_with_two_agents_and_a_command(cx);
    window.change(Application::quit_when_agreed);
    window.click("Quit and stop");

    window.cx.simulate_close();
    window.change(Application::restart_when_agreed);

    assert!(window.accessible("AlertDialog", QUIT_QUESTION).is_none());
    let sent = window.requests.all();
    let stops = sent
        .iter()
        .filter(|request| **request == Request::StopAllPanes);
    assert_eq!(stops.count(), 1);
    window.receive(Event::AllPanesStopped);
    assert!(window.events().contains(&ApplicationEvent::ReadyToQuit));
    assert!(!window.events().contains(&ApplicationEvent::ReadyToRestart));
}

#[gpui::test]
fn the_close_button_of_the_window_asks_too(cx: &mut TestAppContext) {
    let mut window = window_with_two_agents_and_a_command(cx);

    let closes = window.cx.simulate_close();
    window.cx.run_until_parked();

    assert!(!closes);
    assert!(window.accessible("AlertDialog", QUIT_QUESTION).is_some());
}

#[gpui::test]
fn the_question_about_a_command_can_be_switched_off(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    window.receive(running_event(pane, "cargo build"));

    window.press_shortcut(ShortcutAction::ClosePane);
    window.go_to_with_tab_key("Don't ask again for commands. Agents always ask.");
    window.press("space");
    window.go_to_with_tab_key("Close and stop");
    window.press("enter");

    let switched_off = SettingsRequest::Change(SettingChange::AskBeforeStopping(false));
    assert!(window.has_sent(|request| *request == Request::Settings(switched_off.clone())));
    assert!(window.has_sent(|request| *request == Request::ClosePane(pane)));
}

#[gpui::test]
fn an_idle_agent_always_asks_and_offers_no_way_to_stop_asking(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    window.receive(agent_event(pane, AgentStatus::Idle));

    window.press_shortcut(ShortcutAction::CloseTab);

    let question = "Close \"~\" and stop 1 agent?";
    let skip = "Don't ask again for commands. Agents always ask.";
    assert!(window.accessible("AlertDialog", question).is_some());
    assert!(window.accessible("CheckBox", skip).is_none());
}

#[gpui::test]
fn shortcuts_do_nothing_while_a_question_is_open(cx: &mut TestAppContext) {
    let mut window = window_with_two_agents_and_a_command(cx);
    let tabs = window.tab_names().len();

    window.change(Application::quit_when_agreed);
    window.press_shortcut(ShortcutAction::NewTerminal);

    assert_eq!(window.tab_names().len(), tabs);
}
