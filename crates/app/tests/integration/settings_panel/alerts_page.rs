use gpui::TestAppContext;
use omegaterm_app::alerts::permission::NotificationPermission;
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::settings::{AlertSound, SettingChange};

use crate::support::sample_application::SampleSetup;

use super::panel_tester::PanelTester;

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
