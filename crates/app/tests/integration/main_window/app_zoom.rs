use std::sync::Arc;

use gpui::{Modifiers, Pixels, ScrollDelta, ScrollWheelEvent, TestAppContext, point, px, size};
use omegaterm_app::app_zoom::AppZoom;
use omegaterm_app::application::state::Application;
use omegaterm_app::window::system_buttons::place_of_system_buttons;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::settings::{LookSettings, SettingChange, Settings};
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::{Hand, WindowTester};

const HALF_A_PIXEL: Pixels = px(0.5);

fn settings_with(app_zoom: u16) -> Settings {
    Settings {
        look: LookSettings {
            app_zoom,
            ..LookSettings::default()
        },
        ..Settings::default()
    }
}

fn window_at(app_zoom: u16, cx: &mut TestAppContext) -> WindowTester<'_> {
    let setup = SampleSetup {
        settings: settings_with(app_zoom),
        ..SampleSetup::default()
    };
    let window = WindowTester::open(setup, cx);
    window.cx.update(|_, cx| cx.set_reduce_motion(true));
    window
}

fn assert_close(measured: Pixels, wanted: Pixels) {
    let difference = (measured - wanted).abs();
    assert!(difference <= HALF_A_PIXEL, "{measured} is not {wanted}");
}

#[gpui::test]
fn every_step_applies_at_once_to_the_open_window(cx: &mut TestAppContext) {
    let mut window = window_at(100, cx);

    for step in LookSettings::APP_ZOOM_STEPS {
        let settings = settings_with(step);
        let zoom = AppZoom::of(&settings.look);
        window.receive(Event::SettingsChanged(Arc::new(settings)));

        let button = window.place_of("settings").size;
        assert_close(button.width, zoom.enlarge(px(28.0)));
        assert_close(button.height, zoom.enlarge(px(28.0)));
        let below_title_bar = window.place_of("terminal").top();
        assert_close(below_title_bar, zoom.enlarge(px(40.0)));
    }
}

#[gpui::test]
fn buttons_and_menus_are_hit_where_they_are_drawn(cx: &mut TestAppContext) {
    let mut window = window_at(150, cx);
    let tab = window.shown_tab().id;

    for hand in Hand::ALL {
        window.click_with(hand, "settings");
        assert!(window.is_on_screen("settings-panel"));
        window.click_with(hand, "close-settings");
        assert!(!window.is_on_screen("settings-panel"));

        window.click_with(hand, &format!("tab-more-{tab}"));
        assert!(window.is_menu_open("Tab"));
        window.press("escape");
    }
}

#[gpui::test]
fn the_edge_of_the_tab_bar_stays_under_the_pointer(cx: &mut TestAppContext) {
    let mut window = window_at(150, cx);

    window.drag("tab-bar-edge", point(px(450.0), px(400.0)));

    assert_close(window.place_of("terminal").left(), px(450.0));
    let saved_width = window.workspace().layout().tab_bar.width;
    assert!((saved_width - 300.0).abs() < 1.0, "{saved_width}");
}

#[gpui::test]
fn a_divider_stays_under_the_pointer(cx: &mut TestAppContext) {
    let mut window = window_at(150, cx);
    window.split_to_the_right();
    let target = window.place_of("divider").center() + point(px(-60.0), px(0.0));

    window.drag("divider", target);

    assert_close(window.place_of("divider").center().x, target.x);
}

#[gpui::test]
fn a_tab_is_dropped_where_the_pointer_is(cx: &mut TestAppContext) {
    let mut window = window_at(150, cx);
    window.change(Application::open_default_tab);
    let tabs = window.workspace().layout().tabs.clone();
    let target = window.place_of(&format!("tab-{}", tabs[0].id)).center();

    window.drag(&format!("tab-{}", tabs[1].id), target);

    assert_eq!(window.workspace().layout().tabs[0].id, tabs[1].id);
}

#[gpui::test]
fn the_find_bar_grows_with_the_window(cx: &mut TestAppContext) {
    let mut window = window_at(150, cx);

    window.press("cmd-f");

    assert_close(window.place_of("find-bar").size.height, px(48.0));
}

#[gpui::test]
fn the_text_size_shortcuts_leave_the_zoom_alone(cx: &mut TestAppContext) {
    let mut window = window_at(150, cx);

    window.press_shortcut(ShortcutAction::BiggerText);

    assert!(window.has_changed_setting(&SettingChange::FontSize(14.0)));
    let zooms = LookSettings::APP_ZOOM_STEPS.map(SettingChange::AppZoom);
    assert!(!zooms.iter().any(|zoom| window.has_changed_setting(zoom)));
}

#[test]
fn the_buttons_of_the_system_stay_in_the_middle_of_the_title_bar() {
    for (app_zoom, top) in [(50, 3.0), (100, 13.0), (150, 23.0), (200, 33.0)] {
        let zoom = AppZoom::of(&settings_with(app_zoom).look);

        assert_eq!(place_of_system_buttons(zoom), point(px(12.0), px(top)));
    }
}

#[gpui::test]
fn the_last_item_of_a_menu_higher_than_the_window_can_be_reached(cx: &mut TestAppContext) {
    let mut window = window_at(200, cx);
    window.change(Application::open_default_tab);
    let low_window = size(px(1200.0), px(500.0));
    window.cx.simulate_resize(low_window);
    let tab = window.shown_tab().id;
    window.right_click(&format!("tab-{tab}"));
    let last_place_in_menu = point(px(200.0), low_window.height - px(48.0));

    window.cx.simulate_event(ScrollWheelEvent {
        position: last_place_in_menu,
        delta: ScrollDelta::Pixels(point(px(0.0), px(-5000.0))),
        ..ScrollWheelEvent::default()
    });
    window.cx.run_until_parked();
    window
        .cx
        .simulate_click(last_place_in_menu, Modifiers::default());
    window.cx.run_until_parked();

    assert_eq!(window.tab_names().len(), 1);
}
