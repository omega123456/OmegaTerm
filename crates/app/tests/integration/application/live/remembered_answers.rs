use gpui::TestAppContext;
use omegaterm_engine::contract::remembered_state::SettingsPage;
use tempfile::TempDir;

use crate::support::window_tester::WindowTester;

use super::live_app::full_path;
use super::live_window::{close, open_window_in};

const WAY_TO_THE_TABS: &str =
    "Dismiss this tip: Tabs are on the left. Cmd+T opens a tab and Cmd+D splits it.";

fn shows_tips(window: &mut WindowTester<'_>) -> bool {
    window
        .accessible_elements()
        .iter()
        .any(|element| element.label().starts_with("Dismiss this tip"))
}

#[gpui::test]
fn tips_show_once_and_answers_survive_a_restart(cx: &mut TestAppContext) {
    let files = TempDir::new().unwrap();
    let home = full_path(files.path());
    let mut window = open_window_in(&home, cx);
    window.wait_until("the tips show", shows_tips);
    if cfg!(target_os = "macos") {
        assert!(window.accessible("Button", WAY_TO_THE_TABS).is_some());
    }
    window.change(|application, cx| application.ask_about_notifications(true, cx));
    window.click("Not now");
    window.change(|application, cx| application.open_settings(SettingsPage::Mouse, cx));
    window.wait_until("everything is remembered", |window| {
        window.change(|application, _| {
            let remembered = application.remembered();
            remembered.tips_shown && remembered.notifications_declined
        })
    });
    close(window);
    cx.quit();

    let mut window = open_window_in(&home, cx);
    let remembered = window.change(|application, _| application.remembered().clone());
    assert!(remembered.notifications_declined);
    assert!(!shows_tips(&mut window));
    window.change(|application, cx| application.switch_settings(cx));
    let page = window.change(|application, _| application.settings_page());
    assert_eq!(page, Some(SettingsPage::Mouse));
    close(window);
}
