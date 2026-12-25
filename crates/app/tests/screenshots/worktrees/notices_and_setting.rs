use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::worktrees::{CreatedWorktree, WantedWorktree, WorktreeEvent};

use omegaterm_app::application::worktrees::making::{WorktreeSource, WorktreeSpot};

use crate::sample_window::sample_window;
use crate::support::{Screen, assert_matches_accepted, bring_to_the_front, press_in_window};

use super::support::{
    light_settings, main_checkout, receive, receive_overview, repository_event, worktree_folder,
};

const CONTROLS_UP_TO_THE_FOLDER: usize = 14;

fn assert_failed_hook_matches(name: &str, settings: Settings) {
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(settings, cx));

    let screenshot = screen.show_main_window(&application, |cx| {
        let pane = application.read(cx).workspace().visible_panes()[0];
        let source = WorktreeSource {
            pane,
            spot: WorktreeSpot::Tab,
        };
        receive(&application, repository_event(pane, main_checkout()), cx);
        application.update(cx, |application, cx| application.want_worktree(source, cx));
        receive_overview(&application, cx);
        press_in_window("enter", cx);
        let created = WorktreeEvent::Created {
            wanted: WantedWorktree {
                pane,
                place: main_checkout(),
                name: "quiet-otter".into(),
            },
            worktree: CreatedWorktree {
                folder: worktree_folder("quiet-otter"),
                has_hook_failed: true,
            },
        };
        receive(&application, Event::Worktrees(created), cx);
    });

    assert_matches_accepted(name, &screenshot);
}

fn assert_setting_matches(name: &str, typed: &'static str) {
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(Settings::default(), cx));

    let screenshot = screen.show_main_window(&application, |cx| {
        application.update(cx, |application, cx| {
            application.open_settings(SettingsPage::General, cx);
        });
        bring_to_the_front(cx);
        for _ in 0..CONTROLS_UP_TO_THE_FOLDER {
            press_in_window("tab", cx);
        }
        press_in_window(typed, cx);
    });

    assert_matches_accepted(name, &screenshot);
}

#[test]
fn a_failed_hook_looks_as_accepted() {
    assert_failed_hook_matches("worktree_hook_failed", Settings::default());
}

#[test]
fn a_failed_hook_looks_as_accepted_in_a_light_window() {
    assert_failed_hook_matches("worktree_hook_failed_light", light_settings());
}

#[test]
fn a_refused_worktree_folder_looks_as_accepted() {
    assert_setting_matches("settings_worktree_folder_refused", "cmd-a . . / a enter");
}

#[test]
fn the_worktree_folder_looks_as_accepted() {
    assert_setting_matches("settings_worktree_folder", "end");
}
