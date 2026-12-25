use gpui::{Bounds, Pixels, point, px};
use omegaterm_engine::contract::settings::{LookSettings, Settings};

use crate::scene::Scene;
use crate::support::{MAIN_WINDOW_SIZE, bring_to_the_front};

const WHOLE_WINDOW: Bounds<Pixels> = Bounds {
    origin: point(px(0.0), px(0.0)),
    size: MAIN_WINDOW_SIZE,
};

#[test]
fn the_window_with_split_panes_looks_as_accepted() {
    let scene = Scene::of("main_window", WHOLE_WINDOW);
    scene.assert_matches_in_both_themes(|_, cx| bring_to_the_front(cx));
}

#[test]
fn everything_is_larger_and_sharp_at_150_percent() {
    let look = LookSettings {
        app_zoom: 150,
        ..LookSettings::default()
    };
    let settings = Settings {
        look,
        ..Settings::default()
    };
    let scene = Scene {
        settings,
        ..Scene::of("app_zoom_150", WHOLE_WINDOW)
    };
    scene.assert_matches(|_, cx| bring_to_the_front(cx));
}
