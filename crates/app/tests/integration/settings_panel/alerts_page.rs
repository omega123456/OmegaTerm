use gpui::TestAppContext;
use omegaterm_app::alerts::permission::NotificationPermission;
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::settings::{AlertSettings, AlertSound, SettingChange, Settings};

use crate::support::sample_application::SampleSetup;

use super::panel_tester::PanelTester;

const TIME_LIMIT: &str = "Alert from, in seconds";

fn open_with(permission: NotificationPermission, cx: &mut TestAppContext) -> PanelTester<'_> {
    let setup = SampleSetup {
        permission,
        ..SampleSetup::default()
    };
    PanelTester::open_with(setup, SettingsPage::Alerts, cx)
}

#[gpui::test]
fn the_sound_can_be_chosen(cx: &mut TestAppContext) {
    let mut window = open_with(NotificationPermission::Allowed, cx);

    window.click("Sound: Needs you");
    window.click("Sound: All alerts");

    window.assert_changed(&SettingChange::Sound(AlertSound::NeedsYou));
    window.assert_changed(&SettingChange::Sound(AlertSound::All));
}

#[gpui::test]
fn alerts_for_commands_can_be_switched_off(cx: &mut TestAppContext) {
    let mut window = open_with(NotificationPermission::Allowed, cx);

    window.click("command-alerts");

    window.assert_changed(&SettingChange::CommandAlerts(false));
}

#[gpui::test]
fn the_time_limit_for_commands_is_typed(cx: &mut TestAppContext) {
    let mut window = open_with(NotificationPermission::Allowed, cx);

    window.go_to_with_tab_key(TIME_LIMIT);
    window.type_instead("120");
    window.press("enter");

    window.assert_changed(&SettingChange::CommandAlertsFrom(120));
}

#[gpui::test]
fn a_refused_time_limit_is_explained(cx: &mut TestAppContext) {
    let mut window = open_with(NotificationPermission::Allowed, cx);

    window.go_to_with_tab_key(TIME_LIMIT);
    window.type_instead("0");
    window.press("enter");

    let refusal = "Not saved. Type a whole number from 1 to 3600. The number is still 30.";
    assert!(window.accessible("Status", refusal).is_some());
}

#[gpui::test]
fn the_time_limit_follows_the_settings_file(cx: &mut TestAppContext) {
    let mut window = open_with(NotificationPermission::Allowed, cx);

    window.use_settings(Settings {
        alerts: AlertSettings {
            commands_from_seconds: 45,
            ..AlertSettings::default()
        },
        ..Settings::default()
    });

    assert_eq!(window.text_in_field(TIME_LIMIT), "45");
}

#[gpui::test]
fn a_refused_permission_leads_to_the_system_settings(cx: &mut TestAppContext) {
    let mut window = open_with(NotificationPermission::Denied, cx);

    window.click("open-system-settings");

    assert!(window.system.has_opened_settings());
    assert!(!window.is_on_screen("turn-on-notifications"));
}

#[gpui::test]
fn notifications_can_still_be_turned_on_here(cx: &mut TestAppContext) {
    let mut window = open_with(NotificationPermission::NotAsked, cx);
    window
        .system
        .answer_the_question_with(NotificationPermission::Denied);

    window.click("turn-on-notifications");

    assert_eq!(window.system.questions(), 1);
    assert!(window.is_on_screen("open-system-settings"));
}
