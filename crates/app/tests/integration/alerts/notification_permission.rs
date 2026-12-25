use gpui::TestAppContext;
use omegaterm_app::alerts::permission::NotificationPermission;
use omegaterm_engine::contract::activity::ExitStatus;
use omegaterm_engine::contract::agents::AgentStatus;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{agent_event, command_notice_event};
use crate::support::window_tester::WindowTester;

const QUESTION: &str = "Get a notice when an agent needs you, or when an agent or a long command \
     finishes, while omegaTerm is in the background.";

fn open_with(permission: NotificationPermission, cx: &mut TestAppContext) -> WindowTester<'_> {
    let setup = SampleSetup {
        permission,
        ..SampleSetup::default()
    };
    WindowTester::open(setup, cx)
}

fn is_offered(window: &mut WindowTester<'_>) -> bool {
    window.accessible("Status", QUESTION).is_some()
}

fn start_agent(window: &mut WindowTester<'_>) {
    let pane = window.focused_pane();
    window.receive(agent_event(pane, AgentStatus::Working));
}

#[gpui::test]
fn the_strip_offers_notifications_when_the_first_agent_starts(cx: &mut TestAppContext) {
    let mut window = open_with(NotificationPermission::NotAsked, cx);
    assert!(!is_offered(&mut window));

    start_agent(&mut window);

    assert!(is_offered(&mut window));
    assert_eq!(window.system.questions(), 0);
}

#[gpui::test]
fn the_strip_offers_notifications_after_the_first_long_command(cx: &mut TestAppContext) {
    let mut window = open_with(NotificationPermission::NotAsked, cx);
    let pane = window.focused_pane();

    window.receive(command_notice_event(pane, Some(ExitStatus::SUCCESS)));

    assert!(is_offered(&mut window));
}

#[gpui::test]
fn the_system_asks_only_after_turn_on(cx: &mut TestAppContext) {
    let mut window = open_with(NotificationPermission::NotAsked, cx);
    window
        .system
        .answer_the_question_with(NotificationPermission::Allowed);
    start_agent(&mut window);

    window.click("Turn on");

    assert_eq!(window.system.questions(), 1);
    assert!(!is_offered(&mut window));
    let permission = window.change(|application, _| application.notification_permission());
    assert_eq!(permission, NotificationPermission::Allowed);
}

#[gpui::test]
fn not_now_hides_the_offer_for_good(cx: &mut TestAppContext) {
    let mut window = open_with(NotificationPermission::NotAsked, cx);
    start_agent(&mut window);

    window.click("Not now");
    window.receive(
        omegaterm_engine::contract::events::Event::RememberedStateChanged(
            omegaterm_engine::contract::remembered_state::RememberedState {
                notifications_declined: true,
                ..Default::default()
            },
        ),
    );
    start_agent(&mut window);

    assert!(!is_offered(&mut window));
    assert_eq!(window.system.questions(), 0);
}

#[gpui::test]
fn nothing_is_offered_where_the_answer_is_known(cx: &mut TestAppContext) {
    let mut window = open_with(NotificationPermission::Denied, cx);

    start_agent(&mut window);

    assert!(!is_offered(&mut window));
}

#[gpui::test]
fn the_permission_is_looked_up_again_when_the_window_comes_to_the_front(cx: &mut TestAppContext) {
    let mut window = open_with(NotificationPermission::Denied, cx);
    window.go_to_the_background();
    window
        .system
        .change_permission(NotificationPermission::Allowed);

    window.come_to_the_front();

    let permission = window.change(|application, _| application.notification_permission());
    assert_eq!(permission, NotificationPermission::Allowed);
}
