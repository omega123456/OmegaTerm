use gpui::TestAppContext;
use omegaterm_app::application::questions::{QuestionChoice, QuestionKind};
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::contract::worktrees::{
    BranchEnd, CheckedWorktree, RemovalProblem, WantedRemoval, WorktreeContents, WorktreeEntry,
    WorktreeEvent, WorktreeLock, WorktreeRequest, WorktreeState,
};

use crate::support::window_tester::WindowTester;

use super::support::{
    answer_list, check_shows, choose_in_new_tab_menu, clean, enter_worktree, main_checkout,
    note_of, window_in_a_repository, with_changes, worktree,
};

const REMOVE_ALL: &str = "remove-all-clean";
const CONFIRM: &str = "Remove worktrees";

fn show_worktrees(window: &mut WindowTester<'_>, worktrees: Vec<WorktreeEntry>) {
    choose_in_new_tab_menu(window, "Clean up worktrees");
    answer_list(
        window,
        WorktreeEvent::ListRead {
            place: main_checkout(),
            worktrees,
        },
    );
}

fn checked(window: &mut WindowTester<'_>, worktree: WorktreeEntry, state: WorktreeState) {
    answer_list(
        window,
        WorktreeEvent::Checked(CheckedWorktree { worktree, state }),
    );
}

fn requested(window: &WindowTester<'_>) -> Vec<WantedRemoval> {
    window
        .requests
        .all()
        .into_iter()
        .filter_map(|request| match request {
            Request::Worktrees(WorktreeRequest::RemoveIfAllInMain(wanted)) => Some(wanted),
            _ => None,
        })
        .collect()
}

fn complete(window: &mut WindowTester<'_>, branch: BranchEnd) {
    let wanted = requested(window).pop().unwrap();
    window.receive(Event::Worktrees(WorktreeEvent::Removed { wanted, branch }));
}

fn row_note(window: &WindowTester<'_>, name: &str) -> String {
    window.application.read_with(window.cx, |application, _| {
        let list = application.worktree_list().unwrap();
        let row = list.projects[0]
            .rows()
            .iter()
            .find(|row| row.worktree.shown_name() == name)
            .unwrap();
        row.text(&application.panes_in_working_copy(&row.worktree.folder))
            .note
    })
}

fn assert_question_names_the_selection(window: &WindowTester<'_>) {
    window.application.read_with(window.cx, |application, _| {
        let question = application.question().unwrap();
        assert_eq!(question.title, "Remove 2 clean worktrees?");
        assert_eq!(question.choice, Some(QuestionChoice::DeleteBranches));
        assert!(question.is_dangerous());
        let QuestionKind::RemoveCleanWorktrees(selection) = &question.kind else {
            panic!("unexpected question: {question:?}");
        };
        let names: Vec<_> = selection.projects[0]
            .worktrees
            .iter()
            .map(WorktreeEntry::shown_name)
            .collect();
        assert_eq!(names, ["hidden", "visible"]);
        assert!(
            question
                .notes
                .contains(&"1 of them is not shown in the list.".into())
        );
        assert!(
            question
                .notes
                .contains(&"1 worktree is still being checked. It stays.".into())
        );
        assert!(
            question
                .notes
                .iter()
                .any(|note| note.contains("including ignored files such as .env and node_modules"))
        );
    });
}

#[gpui::test]
fn changed_and_unmerged_worktrees_leave_bulk_removal_visible_but_disabled(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    let ahead = worktree("worktree-cleanup");
    let changed = worktree("demo-video");
    show_worktrees(&mut window, vec![ahead.clone(), changed.clone()]);
    let unmerged = WorktreeContents {
        commits_not_in_main: 1,
        ..clean()
    };
    checked(&mut window, ahead, WorktreeState::Checked(unmerged));
    checked(&mut window, changed, WorktreeState::Checked(with_changes()));

    assert!(window.is_on_screen("worktree-worktree-cleanup"));
    window.click(REMOVE_ALL);
    window.application.read_with(window.cx, |application, _| {
        assert_eq!(application.clean_worktree_count(), 0);
        assert!(application.question().is_none());
    });
    assert!(requested(&window).is_empty());
}

#[gpui::test]
fn the_question_names_hidden_clean_worktrees_and_leaves_ineligible_ones(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    window.press_shortcut(ShortcutAction::NewTerminal);
    enter_worktree(&mut window, "open");
    window.press_shortcut(ShortcutAction::PreviousTab);
    let locked = WorktreeEntry {
        lock: Some(WorktreeLock::ByGit),
        ..worktree("locked")
    };
    let missing = WorktreeEntry {
        is_folder_missing: true,
        ..worktree("missing")
    };
    let ordinary = [
        "visible",
        "hidden",
        "open",
        "changed",
        "unmerged",
        "unchecked",
    ];
    let rows = ordinary
        .map(worktree)
        .into_iter()
        .chain([locked.clone(), missing.clone()])
        .collect();
    show_worktrees(&mut window, rows);
    assert!(window.is_on_screen(REMOVE_ALL));
    for name in ["visible", "hidden", "open"] {
        check_shows(&mut window, name, WorktreeState::Checked(clean()));
    }
    let unmerged = WorktreeContents {
        commits_not_in_main: 1,
        ..clean()
    };
    check_shows(
        &mut window,
        "changed",
        WorktreeState::Checked(with_changes()),
    );
    check_shows(&mut window, "unmerged", WorktreeState::Checked(unmerged));
    checked(&mut window, locked, WorktreeState::Locked);
    checked(&mut window, missing, WorktreeState::FolderMissing);
    window.type_instead("VISIBLE");

    window.click(REMOVE_ALL);
    assert!(!window.is_on_screen("worktree-hidden"));
    assert_question_names_the_selection(&window);
    window.click(CONFIRM);
    let calls = requested(&window);
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].worktree, worktree("hidden"));
    assert!(!calls[0].deletes_branch);
    assert!(!calls[0].is_forced);
}

#[gpui::test]
fn the_filter_hides_rows_but_does_not_limit_the_cleanup(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    show_worktrees(&mut window, vec![worktree("clean"), worktree("changed")]);
    check_shows(&mut window, "clean", WorktreeState::Checked(clean()));
    check_shows(
        &mut window,
        "changed",
        WorktreeState::Checked(with_changes()),
    );
    window.click("Worktrees shown: Has work");
    assert!(!window.is_on_screen("worktree-clean"));
    assert!(window.is_on_screen("worktree-changed"));

    window.click(REMOVE_ALL);

    window.application.read_with(window.cx, |application, _| {
        let question = application.question().unwrap();
        let QuestionKind::RemoveCleanWorktrees(selection) = &question.kind else {
            panic!("unexpected question: {question:?}");
        };
        assert_eq!(selection.projects[0].worktrees, vec![worktree("clean")]);
        assert!(
            question
                .notes
                .iter()
                .any(|note| note == "1 of them is not shown in the list.")
        );
    });
}

#[gpui::test]
fn cleanup_continues_after_a_refusal_an_open_worktree_and_close(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    let names = ["a-first", "b-changed", "c-open", "d-last"];
    show_worktrees(&mut window, names.map(worktree).into());
    for name in names {
        check_shows(&mut window, name, WorktreeState::Checked(clean()));
    }
    window.click(REMOVE_ALL);
    window.click("question-choice");
    window.click(CONFIRM);
    let first = requested(&window);
    assert_eq!(first.len(), 1);
    assert!(first[0].deletes_branch);
    assert_eq!(row_note(&window, "a-first"), "Removing…");
    assert!(window.accessible("Button", "Removing 1 of 4…").is_some());
    assert_eq!(row_note(&window, "b-changed"), "Waiting…");
    check_shows(&mut window, "b-changed", WorktreeState::Checked(clean()));
    assert_eq!(row_note(&window, "b-changed"), "Waiting…");

    enter_worktree(&mut window, "c-open");
    complete(&mut window, BranchEnd::KeptByGit);
    let calls = requested(&window);
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[1].worktree, worktree("b-changed"));
    let refusal = WorktreeEvent::NotRemoved {
        wanted: calls[1].clone(),
        problem: RemovalProblem::HasNewChanges(with_changes()),
    };
    window.receive(Event::Worktrees(refusal));

    assert_eq!(row_note(&window, "b-changed"), "Kept: 2 changed files");
    assert_eq!(row_note(&window, "c-open"), "Kept because it is open");
    window.application.read_with(window.cx, |application, _| {
        assert!(application.question().is_none())
    });
    let calls = requested(&window);
    assert_eq!(calls.len(), 3);
    assert_eq!(calls[2].worktree, worktree("d-last"));
    assert!(window.accessible("Button", "Removing 4 of 4…").is_some());
    assert!(calls.iter().all(|wanted| wanted.deletes_branch));
    window.click("close-worktrees");
    complete(&mut window, BranchEnd::Deleted);
    assert_eq!(
        note_of(&window).as_deref(),
        Some("2 worktrees removed, 2 kept. git kept 1 branch, because its work isn't merged.")
    );
}

#[gpui::test]
fn quitting_does_not_start_the_next_removal(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    let names = ["one", "two"];
    show_worktrees(&mut window, names.map(worktree).into());
    for name in names {
        check_shows(&mut window, name, WorktreeState::Checked(clean()));
    }
    window.click(REMOVE_ALL);
    window.click(CONFIRM);
    window.change(Application::quit_when_agreed);
    complete(&mut window, BranchEnd::Kept);
    assert_eq!(requested(&window).len(), 1);
}
