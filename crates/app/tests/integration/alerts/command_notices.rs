use std::sync::Arc;

use gpui::TestAppContext;
use omegaterm_app::alerts::sound::Tune;
use omegaterm_engine::contract::activity::ExitStatus;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::settings::{AlertSettings, AlertSound, Settings};

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::command_notice_event;
use crate::support::window_tester::WindowTester;

const FAILURE: Option<ExitStatus> = Some(ExitStatus(101));
const SUCCESS: Option<ExitStatus> = Some(ExitStatus::SUCCESS);

fn window_with_hidden_pane<'test>(cx: &'test mut TestAppContext) -> (WindowTester<'test>, PaneId) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let hidden_pane = window.focused_pane();
    window.change(|application, cx| application.open_default_tab(cx));
    (window, hidden_pane)
}

#[gpui::test]
fn a_popup_names_the_program_its_result_and_its_time(cx: &mut TestAppContext) {
    let (mut window, hidden_pane) = window_with_hidden_pane(cx);
    let endings = [
        (SUCCESS, "cargo has finished after 2m 8s"),
        (FAILURE, "cargo has failed after 2m 8s"),
        (None, "The command has ended after 2m 8s"),
    ];

    for (exit_status, headline) in endings {
        window.receive(command_notice_event(hidden_pane, exit_status));
        let name = format!("{headline}, Resize bug · main · 1m 47s");
        assert!(window.accessible("Button", &name).is_some(), "{name}");
    }

    window.click(&format!("popup-{hidden_pane}"));
    assert_eq!(window.focused_pane(), hidden_pane);
}

#[gpui::test]
fn in_the_background_the_system_tells_about_a_command(cx: &mut TestAppContext) {
    let (mut window, hidden_pane) = window_with_hidden_pane(cx);
    window.go_to_the_background();

    window.receive(command_notice_event(hidden_pane, FAILURE));

    let notifications = window.system.notifications();
    assert_eq!(notifications.len(), 1);
    assert_eq!(notifications[0].title, "cargo has failed after 2m 8s");
    assert_eq!(notifications[0].body, "Resize bug · main");
    assert_eq!(window.system.unread_count(), 1);
}

#[gpui::test]
fn the_list_shows_a_failed_command_among_the_failures(cx: &mut TestAppContext) {
    let (mut window, hidden_pane) = window_with_hidden_pane(cx);
    let row = format!("notice-{hidden_pane}");
    window.receive(command_notice_event(hidden_pane, FAILURE));
    window.click("notifications");
    window.click("Notifications shown: Failed");
    assert!(window.is_on_screen(&row));

    window.receive(command_notice_event(hidden_pane, SUCCESS));
    assert!(!window.is_on_screen(&row));
}

#[gpui::test]
fn a_command_plays_the_tune_of_its_result(cx: &mut TestAppContext) {
    let (mut window, hidden_pane) = window_with_hidden_pane(cx);
    window.receive(Event::SettingsChanged(Arc::new(Settings {
        alerts: AlertSettings {
            sound: AlertSound::All,
            ..AlertSettings::default()
        },
        ..Settings::default()
    })));

    window.receive(command_notice_event(hidden_pane, SUCCESS));
    window.receive(command_notice_event(hidden_pane, FAILURE));

    assert_eq!(window.system.tunes(), [Tune::Done, Tune::Failed]);
}

#[gpui::test]
fn a_command_notice_is_not_spoken_again(cx: &mut TestAppContext) {
    let (mut window, hidden_pane) = window_with_hidden_pane(cx);
    let spoken_before = window.change(|application, _| application.spoken().number);

    window.receive(command_notice_event(hidden_pane, SUCCESS));

    let spoken_after = window.change(|application, _| application.spoken().number);
    assert_eq!(spoken_after, spoken_before);
}
