use std::sync::Arc;

use gpui::{ClipboardItem, TestAppContext, px, size};
use omegaterm_app::application::events::ApplicationEvent;
use omegaterm_app::window::update_stage::UpdateRequest;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::requests::{PaneRequest, Request};
use omegaterm_engine::contract::settings::{
    LookSettings, SettingChange, Settings, SettingsRequest, TerminalSettings,
};

use crate::support::sample_application::SampleSetup;

use super::panel_tester::PanelTester;

const LABEL: &str = "Lines each pane keeps";
const DESCRIPTION: &str = "A whole number from 1,000 to 100,000. With a smaller number, every pane loses its older lines at once.";
const REFUSAL: &str = "Not saved. Type a whole number from 1,000 to 100,000, digits only. The number in use is still 10,000.";

fn settings_with(scrollback_lines: usize) -> Settings {
    Settings {
        terminal: TerminalSettings {
            scrollback_lines,
            ..TerminalSettings::default()
        },
        ..Settings::default()
    }
}

fn field_with(scrollback_lines: usize, cx: &mut TestAppContext) -> PanelTester<'_> {
    let setup = SampleSetup {
        settings: settings_with(scrollback_lines),
        ..SampleSetup::default()
    };
    let mut window = PanelTester::open_with(setup, SettingsPage::General, cx);
    window.go_to_with_tab_key(LABEL);
    window
}

fn type_instead(text: &str, window: &mut PanelTester<'_>) {
    window.press("cmd-a backspace");
    window.cx.simulate_input(text);
    window.cx.run_until_parked();
}

fn shown_number(window: &mut PanelTester<'_>) -> String {
    let elements = window.accessible_elements();
    let field = elements.iter().find(|element| element.label() == LABEL);
    field.unwrap().state("value").as_str().unwrap().into()
}

fn requested_numbers(window: &PanelTester<'_>) -> Vec<usize> {
    let requests = window.requests.all().into_iter();
    requests
        .filter_map(|request| match request {
            Request::Settings(SettingsRequest::Change(SettingChange::ScrollbackLines(lines))) => {
                Some(lines)
            }
            _ => None,
        })
        .collect()
}

fn explains(text: &str, window: &mut PanelTester<'_>) -> bool {
    window.accessible("Status", text).is_some()
}

#[gpui::test]
fn a_number_is_used_on_enter_and_not_while_it_is_typed(cx: &mut TestAppContext) {
    let mut window = field_with(10_000, cx);

    type_instead("5000", &mut window);
    window.cx.simulate_input("0");
    assert!(requested_numbers(&window).is_empty());

    window.press("enter");
    assert_eq!(requested_numbers(&window), [50_000]);
    assert!(window.has_keyboard_on(LABEL));

    window.press("tab");
    assert_eq!(requested_numbers(&window), [50_000]);
}

#[gpui::test]
fn a_number_is_used_when_the_field_loses_the_keyboard(cx: &mut TestAppContext) {
    let mut window = field_with(10_000, cx);

    type_instead("1000", &mut window);
    window.press("tab");
    assert_eq!(requested_numbers(&window), [1_000]);

    window.use_settings(settings_with(1_000));
    window.click("saved-lines");
    type_instead(" 100000 ", &mut window);
    window.click("terminal");
    assert_eq!(requested_numbers(&window), [1_000, 100_000]);
    assert_eq!(shown_number(&mut window), "100000");
}

#[gpui::test]
fn another_app_in_front_does_not_use_an_unfinished_number(cx: &mut TestAppContext) {
    let mut window = field_with(10_000, cx);
    type_instead("5000", &mut window);

    window.go_to_the_background();
    window.come_to_the_front();
    assert!(requested_numbers(&window).is_empty());

    window.cx.simulate_input("0");
    window.press("enter");
    assert_eq!(requested_numbers(&window), [50_000]);
}

#[gpui::test]
fn anything_else_is_refused_in_words(cx: &mut TestAppContext) {
    let mut window = field_with(10_000, cx);
    assert!(explains(DESCRIPTION, &mut window));

    for typed in [
        "",
        "0",
        "999",
        "100001",
        "99999999999999999999999999",
        "-5000",
        "5000.5",
        "50,000",
        "many",
    ] {
        type_instead(typed, &mut window);
        assert!(!explains(REFUSAL, &mut window), "{typed:?} too early");
        window.press("enter");
        assert!(explains(REFUSAL, &mut window), "{typed:?} with Enter");

        type_instead(typed, &mut window);
        window.press("tab");
        assert!(explains(REFUSAL, &mut window), "{typed:?} with Tab");
        assert_eq!(shown_number(&mut window), typed);
        window.press("shift-tab");
    }

    assert!(requested_numbers(&window).is_empty());
}

#[gpui::test]
fn escape_puts_the_number_in_use_back_and_then_leaves(cx: &mut TestAppContext) {
    let mut window = field_with(10_000, cx);

    for finishing_keys in ["", "enter"] {
        type_instead("50", &mut window);
        if !finishing_keys.is_empty() {
            window.press(finishing_keys);
        }
        window.press("escape");
        assert_eq!(shown_number(&mut window), "10000");
        assert!(explains(DESCRIPTION, &mut window));
        assert!(window.has_keyboard_on(LABEL));
    }

    window.press("escape");
    assert!(window.has_keyboard_on("Terminal"));
    assert!(requested_numbers(&window).is_empty());
}

#[gpui::test]
fn a_number_from_the_file_outside_the_range_stays_as_it_is(cx: &mut TestAppContext) {
    let mut window = field_with(250, cx);
    assert_eq!(shown_number(&mut window), "250");

    window.press("enter");
    window.press("tab");
    window.press("shift-tab");
    type_instead("250", &mut window);
    window.press("tab");

    assert!(explains(DESCRIPTION, &mut window));
    assert_eq!(shown_number(&mut window), "250");
    assert!(requested_numbers(&window).is_empty());
}

#[gpui::test]
fn the_field_follows_the_file_and_undo(cx: &mut TestAppContext) {
    let mut window = field_with(10_000, cx);

    window.use_settings(settings_with(300_000));
    assert_eq!(shown_number(&mut window), "300000");

    type_instead("50", &mut window);
    window.press("tab");
    window.use_settings(settings_with(20_000));
    assert_eq!(shown_number(&mut window), "20000");
    assert!(explains(DESCRIPTION, &mut window));
}

#[gpui::test]
fn a_change_in_the_file_does_not_disturb_typing(cx: &mut TestAppContext) {
    let mut window = field_with(10_000, cx);
    type_instead("500", &mut window);

    window.use_settings(settings_with(20_000));
    assert_eq!(shown_number(&mut window), "500");

    window.press("escape");
    assert_eq!(shown_number(&mut window), "20000");
}

#[gpui::test]
fn closing_the_panel_or_changing_the_page_uses_the_typed_number(cx: &mut TestAppContext) {
    let mut window = field_with(10_000, cx);

    type_instead("20000", &mut window);
    window.press("cmd-,");
    assert!(!window.is_on_screen("settings-panel"));
    assert_eq!(requested_numbers(&window), [20_000]);

    window.press("cmd-,");
    window.go_to_with_tab_key(LABEL);
    type_instead("30000", &mut window);
    window.change(|application, cx| application.open_settings(SettingsPage::Mouse, cx));
    assert_eq!(requested_numbers(&window), [20_000, 30_000]);

    window.click("Settings page: General");
    window.click("saved-lines");
    type_instead("40000", &mut window);
    window.click("close-settings");
    assert_eq!(requested_numbers(&window), [20_000, 30_000, 40_000]);
}

#[gpui::test]
fn closing_the_panel_forgets_a_number_that_cannot_be_used(cx: &mut TestAppContext) {
    let mut window = field_with(10_000, cx);

    type_instead("500", &mut window);
    window.press("cmd-,");
    window.press("cmd-,");

    assert_eq!(shown_number(&mut window), "10000");
    assert!(explains(DESCRIPTION, &mut window));
    assert!(requested_numbers(&window).is_empty());
}

#[gpui::test]
fn keys_stay_in_the_field_and_shortcuts_still_work(cx: &mut TestAppContext) {
    let mut window = field_with(10_000, cx);
    let tabs_before = window.tab_names().len();

    window
        .cx
        .write_to_clipboard(ClipboardItem::new_string("60000".into()));
    window.press("cmd-a cmd-v");
    assert_eq!(shown_number(&mut window), "60000");
    window.press("cmd-t");

    assert_eq!(window.tab_names().len(), tabs_before + 1);
    assert_eq!(requested_numbers(&window), [60_000]);
    let reached_a_pane = window.has_sent(|request| {
        matches!(
            request,
            Request::Pane {
                request: PaneRequest::PressKey(_)
                    | PaneRequest::TypeText(_)
                    | PaneRequest::Paste(_),
                ..
            }
        )
    });
    assert!(!reached_a_pane);
}

#[gpui::test]
fn a_click_that_leaves_a_refused_number_still_counts(cx: &mut TestAppContext) {
    let mut window = field_with(10_000, cx);
    type_instead("5", &mut window);

    window.click("update-button");

    let check = ApplicationEvent::UpdateWanted(UpdateRequest::Check);
    assert!(window.events().contains(&check));
    assert!(explains(REFUSAL, &mut window));
}

#[gpui::test]
fn the_row_fits_in_the_panel_at_every_zoom(cx: &mut TestAppContext) {
    let mut window = field_with(100_000, cx);

    for app_zoom in LookSettings::APP_ZOOM_STEPS {
        let mut settings = settings_with(100_000);
        settings.look.app_zoom = app_zoom;
        window.receive(Event::SettingsChanged(Arc::new(settings)));

        let panel = window.place_of("settings-panel");
        let field = window.place_of("saved-lines");
        assert!(field.right() < panel.right(), "{app_zoom}");
        assert!(field.left() > panel.center().x, "{app_zoom}");
    }
}

#[gpui::test]
fn the_field_and_its_explanation_come_into_view_with_the_keyboard(cx: &mut TestAppContext) {
    let mut settings = settings_with(10_000);
    settings.look.app_zoom = 200;
    let setup = SampleSetup {
        settings,
        ..SampleSetup::default()
    };
    let mut window = PanelTester::open_with(setup, SettingsPage::General, cx);

    for height in [900.0, 500.0] {
        window.cx.simulate_resize(size(px(1200.0), px(height)));
        window.press("cmd-, cmd-,");
        window.go_to_with_tab_key(LABEL);

        let panel = window.place_of("settings-panel");
        let pages = window.place_of("Settings page: General");
        let field = window.place_of("saved-lines");
        let row = window.place_of("saved-lines-row");
        let has_room_for_the_row = row.size.height < panel.bottom() - pages.bottom();
        assert!(field.top() >= pages.bottom(), "{height}");
        assert!(field.bottom() <= panel.bottom(), "{height}");
        assert_eq!(has_room_for_the_row, height == 900.0);
        assert_eq!(row.bottom() <= panel.bottom(), has_room_for_the_row);
    }
}
