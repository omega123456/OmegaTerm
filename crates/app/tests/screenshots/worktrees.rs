use std::path::PathBuf;

use gpui::{App, Bounds, Entity, Pixels, point, px, size};
use omegaterm_app::application::state::Application;
use omegaterm_app::application::worktrees::making::{WorktreeSource, WorktreeSpot};
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::worktrees::{
    ChangedFile, CheckedWorktree, WorktreeContents, WorktreeEntry, WorktreeEvent,
    WorktreeListRound, WorktreeLock, WorktreeState,
};

use crate::sample_worktrees::{
    main_checkout, receive, receive_overview, repository_event, worktree, worktree_place,
};
use crate::scene::Scene;
use crate::support::press_in_window;

const NAME: &str = "quiet-otter";
const NEW_WORKTREE: Bounds<Pixels> = Bounds {
    origin: point(px(330.0), px(210.0)),
    size: size(px(440.0), px(240.0)),
};
const REMOVAL: Bounds<Pixels> = Bounds {
    origin: point(px(330.0), px(90.0)),
    size: size(px(440.0), px(480.0)),
};
const LIST_OF_WORKTREES: Bounds<Pixels> = Bounds {
    origin: point(px(220.0), px(67.0)),
    size: size(px(660.0), px(526.0)),
};

fn first_pane_enters(place: &str, application: &Entity<Application>, cx: &mut App) {
    let pane = application.read(cx).workspace().visible_panes()[0];
    let event = repository_event(pane, worktree_place(place));
    receive(application, event, cx);
}

fn ask_for_a_new_worktree(application: &Entity<Application>, cx: &mut App) {
    let source = WorktreeSource {
        pane: application.read(cx).workspace().focused_pane().unwrap().id,
        spot: WorktreeSpot::Tab,
    };
    let is_in_repository = repository_event(source.pane, main_checkout());
    receive(application, is_in_repository, cx);
    application.update(cx, |application, cx| application.want_worktree(source, cx));
    receive_overview(application, cx);
}

#[test]
fn the_dialog_for_a_new_worktree_looks_as_accepted_with_a_refused_name() {
    let scene = Scene::of("worktree_dialog", NEW_WORKTREE);
    scene.assert_matches_in_both_themes(|application, cx| {
        ask_for_a_new_worktree(application, cx);
        press_in_window("cmd-a backspace", cx);
        press_in_window("w i n d o w s - a r m", cx);
    });
}

fn clean() -> WorktreeContents {
    WorktreeContents {
        main_name: "main".into(),
        ..WorktreeContents::default()
    }
}

fn with_changes() -> WorktreeContents {
    let changed = |path: &str| ChangedFile {
        path: path.into(),
        is_new: false,
    };
    let new = |path: &str| ChangedFile {
        path: path.into(),
        is_new: true,
    };
    WorktreeContents {
        changed_files: vec![
            changed("src/alerts/alert_centre.rs"),
            changed("src/alerts/notice_row.rs"),
            new("src/alerts/command_alert.rs"),
        ],
        ..clean()
    }
}

fn checked(name: &str, state: WorktreeState) -> Event {
    Event::Worktrees(WorktreeEvent::Checked(CheckedWorktree {
        worktree: worktree(name),
        state,
    }))
}

#[test]
fn the_question_before_losing_changes_looks_as_accepted() {
    let scene = Scene::of("worktree_removal", REMOVAL);
    scene.assert_matches_in_both_themes(|application, cx| {
        first_pane_enters(NAME, application, cx);
        application.update(cx, |application, _| {
            let pane = application.workspace().visible_panes()[0];
            application.want_worktree_removed(pane);
        });
        let state = WorktreeState::Checked(with_changes());
        receive(application, checked(NAME, state), cx);
    });
}

const FIRST_LIST_ROUND: WorktreeListRound = WorktreeListRound(1);

fn receive_list(application: &Entity<Application>, answer: WorktreeEvent, cx: &mut App) {
    let event = Event::WorktreeListAnswer {
        round: FIRST_LIST_ROUND,
        answer,
    };
    receive(application, event, cx);
}

fn show_list(application: &Entity<Application>, cx: &mut App) {
    let first = application.read(cx).workspace().visible_panes()[0];
    let mut first_project = worktree_place("command-alerts");
    first_project.main_folder = PathBuf::from("/Projects/omegaTerm");
    receive(
        application,
        repository_event(first, first_project.clone()),
        cx,
    );
    application.update(cx, Application::open_default_tab);
    let other = application.read(cx).workspace().visible_panes()[0];
    let mut second_project = main_checkout();
    second_project.project = "release-tools".into();
    second_project.main_folder = first_project.main_folder.with_file_name("release-tools");
    second_project.folder = second_project.main_folder.clone();
    receive(
        application,
        repository_event(other, second_project.clone()),
        cx,
    );
    application.update(cx, |application, cx| application.focus_pane(first, cx));
    let names = ["command-alerts", "fix-scroll", "prompt-settings"];
    application.update(cx, Application::want_worktree_list);
    let answer = WorktreeEvent::ListRead {
        place: first_project,
        worktrees: names.map(worktree).into(),
    };
    receive_list(application, answer, cx);
    let answer = WorktreeEvent::ListRead {
        place: second_project,
        worktrees: vec![
            worktree("try-new-font"),
            WorktreeEntry {
                lock: Some(WorktreeLock::ByGit),
                ..worktree("agent-7f2c")
            },
        ],
    };
    receive_list(application, answer, cx);
    let ahead = WorktreeContents {
        commits_not_in_main: 2,
        ..clean()
    };
    for (name, state) in [
        ("command-alerts", WorktreeState::Checked(clean())),
        ("fix-scroll", WorktreeState::Checked(ahead)),
        ("prompt-settings", WorktreeState::Checked(clean())),
        ("try-new-font", WorktreeState::Checked(with_changes())),
        ("agent-7f2c", WorktreeState::Locked),
    ] {
        receive(application, checked(name, state), cx);
    }
    press_in_window("home", cx);
}

#[test]
fn the_list_of_worktrees_looks_as_accepted() {
    Scene::of("worktree_list", LIST_OF_WORKTREES).assert_matches_in_both_themes(show_list);
}
