mod app_zoom;

use omegaterm_engine::contract::settings::{LookSettings, Settings, ThemeName};

use crate::sample_window::sample_window;
use crate::support::{Screen, assert_matches_accepted, bring_to_the_front};

#[test]
fn the_window_with_split_panes_looks_as_accepted() {
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(Settings::default(), cx));

    let screenshot = screen.show_main_window(&application, bring_to_the_front);

    assert_matches_accepted("main_window", &screenshot);
}

fn assert_theme_matches(name: &str, theme: ThemeName) {
    let mut screen = Screen::new();
    let settings = Settings {
        look: LookSettings {
            theme,
            ..LookSettings::default()
        },
        ..Settings::default()
    };
    let application = screen.update(|cx| sample_window(settings, cx));

    let screenshot = screen.show_main_window(&application, bring_to_the_front);

    assert_matches_accepted(name, &screenshot);
}

#[test]
fn the_window_in_the_light_theme_looks_as_accepted() {
    assert_theme_matches("main_window_light", ThemeName::LIGHT_SYSTEM);
}

#[test]
fn the_window_in_the_graphite_theme_looks_as_accepted() {
    assert_theme_matches("main_window_graphite", ThemeName::Graphite);
}
