use gpui::{App, Entity};
use omegaterm_app::application::questions::ClosingTarget;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::worktrees::{
    ChangedFile, CheckedWorktree, WorktreeContents, WorktreeEntry, WorktreeEvent, WorktreeState,
};

use crate::sample_window::sample_window;
use crate::support::{Screen, assert_matches_accepted};

use super::support::{
    light_settings, main_checkout, receive, repository_event, worktree, worktree_place,
};

const NAME: &str = "quiet-otter";

fn assert_picture(
    name: &str,
    settings: Settings,
    show: impl FnOnce(&Entity<Application>, &mut App),
) {
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(settings, cx));
    let screenshot = screen.show_main_window(&application, |cx| show(&application, cx));
    assert_matches_accepted(name, &screenshot);
}

fn large_settings() -> Settings {
    let mut settings = Settings::default();
    settings.look.app_zoom = 200;
    settings
}

fn clean() -> WorktreeContents {
    WorktreeContents {
        main_name: "main".into(),
        ..WorktreeContents::default()
    }
}

fn with_changes(count: usize) -> WorktreeContents {
    let files = ["src/alerts/alert_centre.rs", "src/alerts/notice_row.rs"];
    let new_files = (1..).map(|number| format!("src/alerts/command_alert_{number}.rs"));
    let changed = files.map(|path| ChangedFile {
        path: path.into(),
        is_new: false,
    });
    let new = new_files.map(|path| ChangedFile { path, is_new: true });
    WorktreeContents {
        changed_files: changed.into_iter().chain(new).take(count).collect(),
        ..clean()
    }
}

fn checked(name: &str, state: WorktreeState) -> Event {
    Event::Worktrees(WorktreeEvent::Checked(CheckedWorktree {
        worktree: worktree(name),
        state,
    }))
}

fn ask_about(contents: WorktreeContents) -> impl FnOnce(&Entity<Application>, &mut App) {
    move |application, cx| {
        let panes = application.read(cx).workspace().visible_panes();
        for pane in &panes {
            receive(
                application,
                repository_event(*pane, worktree_place(NAME)),
                cx,
            );
        }
        application.update(cx, |application, _| {
            application.want_worktree_removed(panes[0]);
        });
        let state = WorktreeState::Checked(contents);
        receive(application, checked(NAME, state), cx);
    }
}

fn show_list(application: &Entity<Application>, cx: &mut App) {
    let pane = application.read(cx).workspace().visible_panes()[0];
    let is_open = repository_event(pane, worktree_place("command-alerts"));
    receive(application, is_open, cx);
    let names = [
        "command-alerts",
        "fix-scroll",
        "prompt-settings",
        "try-new-font",
        "old-experiment",
        "agent-7f2c",
        "feature/checkout-address-lookup-for-returning-guests",
    ];
    let list = WorktreeEvent::ListRead {
        place: main_checkout(),
        worktrees: names
            .map(worktree)
            .into_iter()
            .collect::<Vec<WorktreeEntry>>(),
    };
    receive(application, Event::Worktrees(list), cx);
    let ahead = WorktreeContents {
        commits_not_in_main: 2,
        ..clean()
    };
    for (name, state) in [
        ("fix-scroll", WorktreeState::Checked(ahead)),
        ("prompt-settings", WorktreeState::Checked(clean())),
        ("try-new-font", WorktreeState::Checked(with_changes(3))),
        ("old-experiment", WorktreeState::FolderMissing),
        ("agent-7f2c", WorktreeState::Locked),
    ] {
        receive(application, checked(name, state), cx);
    }
}

#[test]
fn removing_a_clean_worktree_looks_as_accepted() {
    assert_picture("worktree_removal", Settings::default(), ask_about(clean()));
}

#[test]
fn losing_changes_looks_as_accepted() {
    let question = ask_about(with_changes(3));
    assert_picture("worktree_removal_forced", Settings::default(), question);
}

#[test]
fn losing_many_changes_looks_as_accepted_in_a_light_window() {
    let question = ask_about(with_changes(12));
    assert_picture("worktree_removal_forced_light", light_settings(), question);
}

#[test]
fn a_large_question_about_removing_stays_inside_the_window() {
    let question = ask_about(with_changes(3));
    assert_picture("worktree_removal_at_200", large_settings(), question);
}

#[test]
fn closing_a_worktree_tab_looks_as_accepted() {
    assert_picture("worktree_close", Settings::default(), |application, cx| {
        let pane = application.read(cx).workspace().visible_panes()[0];
        receive(
            application,
            repository_event(pane, worktree_place(NAME)),
            cx,
        );
        application.update(cx, |application, cx| {
            application.close_when_agreed(ClosingTarget::Pane(pane), cx);
        });
    });
}

#[test]
fn the_list_of_worktrees_looks_as_accepted() {
    assert_picture("worktree_list", Settings::default(), show_list);
}

#[test]
fn the_list_of_worktrees_looks_as_accepted_in_a_light_window() {
    assert_picture("worktree_list_light", light_settings(), show_list);
}

#[test]
fn a_large_list_of_worktrees_stays_inside_the_window() {
    assert_picture("worktree_list_at_200", large_settings(), show_list);
}
