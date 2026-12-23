mod app_zoom;

use omegaterm_engine::contract::settings::{LookSettings, Settings, ThemeName};

use crate::sample_window::sample_window;
use crate::support::{Screen, assert_matches_accepted};

#[test]
fn the_window_with_split_panes_looks_as_accepted() {
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(Settings::default(), cx));

    let screenshot = screen.show_main_window(&application, |_| {});

    assert_matches_accepted("main_window", &screenshot);
}

#[test]
fn the_window_in_the_light_theme_looks_as_accepted() {
    let mut screen = Screen::new();
    let settings = Settings {
        look: LookSettings {
            theme: ThemeName::LIGHT_SYSTEM,
            ..LookSettings::default()
        },
        ..Settings::default()
    };
    let application = screen.update(|cx| sample_window(settings, cx));

    let screenshot = screen.show_main_window(&application, |_| {});

    assert_matches_accepted("main_window_light", &screenshot);
}
