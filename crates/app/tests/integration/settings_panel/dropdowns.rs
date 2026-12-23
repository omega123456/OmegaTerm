use gpui::{Pixels, Size, TestAppContext, px, size};
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::settings::{LookSettings, SettingChange, Settings};

use super::panel_tester::PanelTester;

const LONG_NAME: &str = "Source Code Pro for Powerline Extra Light";
const ENDLESS_NAME: &str = "A name of a font that is so long that no window could ever show it as a whole, whatever its size may be";
const WIDE_WINDOW: Size<Pixels> = size(px(1200.0), px(760.0));
const NARROW_WINDOW: Size<Pixels> = size(px(600.0), px(500.0));
const WIDTH_OF_A_LETTER: f32 = 8.4;

fn width_of(name: &str) -> Pixels {
    name.chars().map(|_| px(WIDTH_OF_A_LETTER)).sum()
}

fn panel_with_font<'test>(
    name: &str,
    window_size: Size<Pixels>,
    cx: &'test mut TestAppContext,
) -> PanelTester<'test> {
    let mut window = PanelTester::open(SettingsPage::Look, cx);
    window.cx.simulate_resize(window_size);
    window.use_settings(Settings {
        look: LookSettings {
            font_family: name.into(),
            ..LookSettings::default()
        },
        ..Settings::default()
    });
    window.cx.run_until_parked();
    window.go_to_with_tab_key("Font");
    window
}

#[gpui::test]
fn the_open_list_is_wide_enough_for_the_longest_name(cx: &mut TestAppContext) {
    let mut window = panel_with_font(LONG_NAME, WIDE_WINDOW, cx);

    window.click("Font");

    let name = window.place_of(&format!("name: {LONG_NAME}"));
    assert!(name.size.width >= width_of(LONG_NAME), "{name:?}");
    assert!(name.left() >= px(0.0));
    assert!(name.right() <= WIDE_WINDOW.width);
}

#[gpui::test]
fn a_name_that_fits_in_no_list_is_cut_inside_the_window_and_spoken_whole(cx: &mut TestAppContext) {
    let mut window = panel_with_font(ENDLESS_NAME, NARROW_WINDOW, cx);

    window.click("Font");

    let name = window.place_of(&format!("name: {ENDLESS_NAME}"));
    assert!(name.left() >= px(0.0));
    assert!(name.right() <= NARROW_WINDOW.width);
    let is_spoken = window
        .accessible_elements()
        .iter()
        .any(|element| element.role() == "ListItem" && element.label() == ENDLESS_NAME);
    assert!(is_spoken);
}

#[gpui::test]
fn the_closed_field_uses_the_room_beside_its_label(cx: &mut TestAppContext) {
    let mut window = panel_with_font(LONG_NAME, WIDE_WINDOW, cx);

    let panel = window.place_of("settings-panel");
    let field = window.place_of("Font");

    assert!(field.right() >= panel.right() - px(16.0));
    assert!(field.size.width >= px(240.0), "{field:?}");
    let spoken = window.element_with_keyboard().unwrap();
    assert_eq!(*spoken.state("value"), LONG_NAME);
}

#[gpui::test]
fn every_closed_field_stays_inside_the_panel(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::General, cx);
    let panel = window.place_of("settings-panel");

    for label in ["Opens in new tabs and splits", "Check for updates"] {
        let field = window.place_of(label);
        assert!(field.right() <= panel.right(), "{label}: {field:?}");
        assert!(field.size.width >= px(168.0), "{label}: {field:?}");
    }
}

#[gpui::test]
fn the_zoom_field_offers_every_step_and_changes_the_zoom(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Look, cx);
    window.go_to_with_tab_key("Zoom");
    let field = window.element_with_keyboard().unwrap();
    assert_eq!(*field.state("value"), "100%");

    window.click("Zoom");
    window.click("name: 105%");

    window.assert_changed(&SettingChange::AppZoom(105));
}
