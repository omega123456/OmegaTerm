use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::settings::{LookSettings, Settings};

use crate::sample_window::sample_window;
use crate::support::{Screen, assert_matches_accepted};

fn assert_window_matches(name: &str, app_zoom: u16) {
    let look = LookSettings {
        app_zoom,
        ..LookSettings::default()
    };
    let settings = Settings {
        look,
        ..Settings::default()
    };
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(settings, cx));

    let screenshot = screen.show_main_window(&application, |cx| {
        application.update(cx, |application, cx| {
            application.open_settings(SettingsPage::Look, cx);
        });
    });

    assert_matches_accepted(name, &screenshot);
}

#[test]
fn everything_is_smaller_and_sharp_at_75_percent() {
    assert_window_matches("app_zoom_75", 75);
}

#[test]
fn everything_is_larger_and_sharp_at_150_percent() {
    assert_window_matches("app_zoom_150", 150);
}
