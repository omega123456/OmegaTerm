use std::fs;

use gpui::TestAppContext;
use omegaterm_engine::contract::remembered_state::SettingsPage;
use tempfile::TempDir;

use crate::support::window_tester::WindowTester;

use super::live_app::full_path;
use super::live_window::{close, open_window_in};

const FONT_SIZE_IN_THE_FILE: f64 = 17.0;
const SAVED_LINES: &str = "Lines each pane keeps";
const PROBLEM: &str =
    "Line 2. There is no setting called \"fontsize\". Did you mean \"font_size\"?";

#[gpui::test]
fn the_panel_and_the_file_stay_in_step(cx: &mut TestAppContext) {
    let files = TempDir::new().unwrap();
    let home = full_path(files.path());
    let file = home.join(".omegaterm/settings.toml");
    let mut window = open_window_in(&home, cx);
    window.change(|application, cx| application.open_settings(SettingsPage::Look, cx));

    window.click("theme-Nord");
    window.wait_until("the theme is in the file", |_| {
        fs::read_to_string(&file)
            .unwrap_or_default()
            .contains("theme = \"Nord\"")
    });

    fs::write(&file, "font_size = 17.0\nfontsize = 3\n").unwrap();
    window.wait_until("the slider follows the file", |window| {
        let slider = window.accessible("Slider", "Font size");
        slider.is_some_and(|slider| *slider.state("numeric_value") == FONT_SIZE_IN_THE_FILE)
    });
    assert!(window.is_on_screen("notice-strip"));
    window.click("Settings page: General");
    assert!(window.accessible("ListItem", PROBLEM).is_some());
    close(window);
}

#[gpui::test]
fn a_typed_number_of_saved_lines_reaches_the_file_and_can_be_undone(cx: &mut TestAppContext) {
    let files = TempDir::new().unwrap();
    let home = full_path(files.path());
    let file = home.join(".omegaterm/settings.toml");
    fs::create_dir_all(home.join(".omegaterm")).unwrap();
    fs::write(&file, "[terminal]\nscrollback_lines = 300000\n").unwrap();
    let mut window = open_window_in(&home, cx);
    window.change(|application, cx| application.open_settings(SettingsPage::General, cx));
    window.wait_until("the field shows the number in the file", |window| {
        shown_saved_lines(window) == "300000"
    });

    window.go_to_with_tab_key(SAVED_LINES);
    window.press("cmd-a backspace");
    window.cx.simulate_input("50000");
    window.press("enter");
    window.wait_until("the number is in the file", |_| {
        fs::read_to_string(&file).is_ok_and(|text| text.contains("scrollback_lines = 50000"))
    });

    window.click("undo-settings");
    window.wait_until("the number of the file is back", |window| {
        let is_in_the_file =
            fs::read_to_string(&file).is_ok_and(|text| text.contains("scrollback_lines = 300000"));
        is_in_the_file && shown_saved_lines(window) == "300000"
    });
    close(window);
}

fn shown_saved_lines(window: &mut WindowTester<'_>) -> String {
    let elements = window.accessible_elements();
    let field = elements
        .iter()
        .find(|element| element.label() == SAVED_LINES);
    field.unwrap().state("value").as_str().unwrap().into()
}
