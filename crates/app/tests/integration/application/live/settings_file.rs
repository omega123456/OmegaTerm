use std::fs;

use gpui::TestAppContext;
use omegaterm_engine::contract::remembered_state::SettingsPage;
use tempfile::TempDir;

use super::live_app::full_path;
use super::live_window::{close, open_window_in};

const FONT_SIZE_IN_THE_FILE: f64 = 17.0;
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
