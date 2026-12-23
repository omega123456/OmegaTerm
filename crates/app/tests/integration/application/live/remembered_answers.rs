use std::path::Path;
use std::sync::Arc;

use gpui::TestAppContext;
use omegaterm_engine::contract::remembered_state::{RememberedState, SettingsPage};
use omegaterm_engine::engine::{Engine, EnginePlaces};
use omegaterm_engine::folders::{BundledFolders, PersonalFolders};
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
fn shown_tips_and_answers_are_still_known_at_the_next_start(cx: &mut TestAppContext) {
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
            let has_kept_the_page = remembered.last_settings_page == SettingsPage::Mouse;
            remembered.tips_shown && remembered.notifications_declined && has_kept_the_page
        })
    });
    close(window);

    let saved = saved_state_in(&home);
    assert!(saved.tips_shown);
    assert!(saved.notifications_declined);
    assert_eq!(saved.last_settings_page, SettingsPage::Mouse);
}

fn saved_state_in(home: &Path) -> RememberedState {
    let places = EnginePlaces {
        folders: PersonalFolders::in_home(home),
        bundled: BundledFolders::of_current_program().unwrap(),
        rule_publisher: None,
    };
    let next_start = Engine::open(places, Arc::new(|_| {})).unwrap();
    next_start.saved.remembered
}
