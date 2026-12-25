use gpui::{App, Entity};
use omegaterm_app::application::state::Application;
use omegaterm_app::application::worktrees::making::{WorktreeSource, WorktreeSpot};
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::worktrees::{WantedWorktree, WorktreeEvent, WorktreeProblem};

use crate::sample_window::sample_window;
use crate::support::{Screen, assert_matches_accepted, press_in_window};

use super::support::{light_settings, main_checkout, receive, receive_overview, repository_event};

fn source_in(application: &Application) -> WorktreeSource {
    WorktreeSource {
        pane: application.workspace().focused_pane().unwrap().id,
        spot: WorktreeSpot::Tab,
    }
}

fn open_dialog(application: &Entity<Application>, cx: &mut App) {
    let source = source_in(application.read(cx));
    receive(
        application,
        repository_event(source.pane, main_checkout()),
        cx,
    );
    application.update(cx, |application, cx| application.want_worktree(source, cx));
    receive_overview(application, cx);
}

fn assert_dialog_matches(
    name: &str,
    settings: Settings,
    after_opening: impl FnOnce(&Entity<Application>, &mut App),
) {
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(settings, cx));

    let screenshot = screen.show_main_window(&application, |cx| {
        open_dialog(&application, cx);
        after_opening(&application, cx);
    });

    assert_matches_accepted(name, &screenshot);
}

fn type_slowly(name: &'static str, cx: &mut App) {
    press_in_window("cmd-a backspace", cx);
    press_in_window(name, cx);
}

#[test]
fn the_dialog_for_a_new_worktree_looks_as_accepted() {
    assert_dialog_matches("worktree_dialog", Settings::default(), |_, _| {});
}

#[test]
fn the_dialog_for_a_new_worktree_looks_as_accepted_in_a_light_window() {
    assert_dialog_matches("worktree_dialog_light", light_settings(), |_, _| {});
}

#[test]
fn a_large_dialog_for_a_new_worktree_stays_inside_the_window() {
    let mut settings = Settings::default();
    settings.look.app_zoom = 200;
    assert_dialog_matches("worktree_dialog_at_200", settings, |_, _| {});
}

#[test]
fn a_refused_name_looks_as_accepted() {
    assert_dialog_matches("worktree_dialog_refused", Settings::default(), |_, cx| {
        type_slowly("w i n d o w s - a r m", cx);
    });
}

#[test]
fn a_worktree_being_made_looks_as_accepted() {
    assert_dialog_matches("worktree_dialog_creating", Settings::default(), |_, cx| {
        press_in_window("enter", cx);
    });
}

#[test]
fn a_failed_worktree_looks_as_accepted() {
    let settings = Settings::default();
    assert_dialog_matches("worktree_dialog_failed", settings, |application, cx| {
        let source = source_in(application.read(cx));
        press_in_window("enter", cx);
        let event = WorktreeEvent::NotCreated {
            wanted: WantedWorktree {
                pane: source.pane,
                place: main_checkout(),
                name: "quiet-otter".into(),
            },
            problem: WorktreeProblem::Refused,
        };
        receive(application, Event::Worktrees(event), cx);
    });
}
