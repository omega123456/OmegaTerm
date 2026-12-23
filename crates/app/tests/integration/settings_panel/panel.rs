use gpui::{TestAppContext, px, size};
use omegaterm_engine::contract::remembered_state::{RememberRequest, SettingsPage};
use omegaterm_engine::contract::requests::{PaneRequest, Request};
use omegaterm_engine::contract::settings::SettingsRequest;

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

use super::panel_tester::PanelTester;

const PANEL_WIDTH: f32 = 320.0;

fn smallest_columns(window: &WindowTester<'_>) -> u16 {
    let columns = window.requests.all().into_iter().filter_map(|request| {
        let Request::Pane {
            request: PaneRequest::Resize(size),
            ..
        } = request
        else {
            return None;
        };
        Some(size.columns)
    });
    columns.min().unwrap()
}

#[gpui::test]
fn the_shortcut_opens_and_closes_the_panel(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);

    window.press("cmd-,");
    assert!(window.is_on_screen("settings-panel"));
    assert!(window.has_keyboard_on("Settings"));

    window.press("cmd-,");
    assert!(!window.is_on_screen("settings-panel"));
    assert!(window.has_keyboard_on("Terminal"));
}

#[gpui::test]
fn the_panel_takes_its_room_from_the_panes(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.cx.update(|_, cx| cx.set_reduce_motion(true));
    let columns_before = smallest_columns(&window);
    let right_before = window.place_of("panes").right();

    window.press("cmd-,");

    assert_eq!(
        window.place_of("panes").right(),
        right_before - px(PANEL_WIDTH)
    );
    assert!(smallest_columns(&window) < columns_before);
}

#[gpui::test]
fn in_a_narrow_window_the_panel_lies_over_the_panes(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::General, cx);

    window.cx.simulate_resize(size(px(600.0), px(500.0)));
    window.cx.run_until_parked();

    let panel = window.place_of("settings-panel");
    let panes = window.place_of("panes");
    assert_eq!(panel.right(), panes.right());
    assert!(panel.top() > panes.top());
}

#[gpui::test]
fn the_last_page_is_remembered(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::General, cx);

    window.click("Settings page: Mouse");
    let last_page = Request::Remember(RememberRequest::LastSettingsPage(SettingsPage::Mouse));
    assert!(window.has_sent(|request| *request == last_page));

    window.press("cmd-,");
    window.press("cmd-,");
    let mouse = window.accessible("RadioButton", "Mouse").unwrap();
    assert_eq!(mouse.state("selected"), true);
}

#[gpui::test]
fn every_page_can_be_opened_with_the_keyboard(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::General, cx);

    for page in ["Look", "Keys", "Mouse", "Alerts", "General"] {
        window.change(|application, cx| application.open_settings(SettingsPage::General, cx));
        window.use_control(page, "enter");
        let chosen = window.accessible("RadioButton", page).unwrap();
        assert_eq!(chosen.state("selected"), true, "{page}");
    }
}

#[gpui::test]
fn escape_gives_the_keyboard_back_to_the_pane(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Mouse, cx);

    window.press("escape");

    assert!(window.has_keyboard_on("Terminal"));
    assert!(window.is_on_screen("settings-panel"));
}

#[gpui::test]
fn a_control_that_gets_the_keyboard_scrolls_into_view(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Look, cx);
    let panel = window.place_of("settings-panel");
    assert!(window.place_of("Tab rows: One line").top() > panel.bottom());

    window.go_to_with_tab_key("One line");

    assert!(window.place_of("Tab rows: One line").bottom() <= panel.bottom());
}

#[gpui::test]
fn undo_steps_back(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Mouse, cx);

    window.click("undo-settings");

    assert!(window.has_requested(&SettingsRequest::Undo));
}
