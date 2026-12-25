use std::time::Duration;

use gpui::TestAppContext;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::contract::worktrees::{
    WorktreeEvent, WorktreeOverview, WorktreeProblem, WorktreeRequest,
};

use crate::support::window_tester::WindowTester;

use super::support::{
    MAIN_BUTTON, SUGGESTED_NAME, answer_with, choose_in_new_tab_menu, finish_creation,
    has_asked_for, main_checkout, open_dialog, overview, place_in_worktree, repository_event,
    type_name, wanted_worktree, window_in_a_repository, worktree_folder,
};

const DIALOG: &str = "New worktree for omegaTerm";

fn note(window: &mut WindowTester<'_>) -> String {
    let elements = window.accessible_elements().into_iter();
    let mut notes = elements.filter(|element| element.id().contains("worktree-note"));
    notes.next().unwrap().label().to_owned()
}

fn button(window: &mut WindowTester<'_>) -> (String, bool) {
    let elements = window.accessible_elements().into_iter();
    let mut buttons = elements.filter(|element| element.id().contains(MAIN_BUTTON));
    let button = buttons.next().unwrap();
    (button.label().to_owned(), button.can_be_clicked())
}

fn fail_with(window: &mut WindowTester<'_>, problem: WorktreeProblem) {
    let wanted = wanted_worktree(window).unwrap();
    let event = WorktreeEvent::NotCreated { wanted, problem };
    window.receive(Event::Worktrees(event));
}

fn assert_refused(window: &mut WindowTester<'_>, name: &str, reason: &str) {
    type_name(window, name);
    let note = note(window);
    assert!(note.contains(reason), "{name:?} gives {note:?}");
    assert_eq!(button(window), ("Open tab".into(), false), "{name:?}");
    window.press("enter");
    assert_eq!(wanted_worktree(window), None);
}

#[gpui::test]
fn the_dialog_opens_when_git_has_answered(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);

    choose_in_new_tab_menu(&mut window, "New worktree");
    let question = WorktreeRequest::ReadOverview(main_checkout());
    assert!(has_asked_for(&window, &question));
    assert!(window.accessible("Dialog", DIALOG).is_none());

    answer_with(&mut window, overview());
    assert!(window.accessible("Dialog", DIALOG).is_some());
    let note = note(&mut window);
    assert!(note.starts_with("Starts from main. Your 3 uncommitted changes stay in main."));
    assert!(note.ends_with(SUGGESTED_NAME));
    assert_eq!(button(&mut window), ("Open tab".into(), true));
}

#[gpui::test]
fn enter_makes_a_worktree_with_the_suggested_name(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    let pane = window.focused_pane();
    open_dialog(&mut window);

    window.press("enter");

    let wanted = wanted_worktree(&window).unwrap();
    assert_eq!(wanted.name, SUGGESTED_NAME);
    assert_eq!(wanted.pane, pane);
    assert_eq!(wanted.place, main_checkout());
    assert_eq!(note(&mut window), "Creating the worktree.");
    assert_eq!(button(&mut window), ("Creating…".into(), false));

    window.let_time_pass(Duration::from_secs(5));
    assert!(note(&mut window).starts_with("Still creating."));

    finish_creation(&mut window, worktree_folder(SUGGESTED_NAME));
    assert!(window.accessible("Dialog", DIALOG).is_none());
    assert_eq!(window.workspace().layout().tabs.len(), 2);
}

#[gpui::test]
fn the_note_follows_the_typed_name(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    open_dialog(&mut window);

    type_name(&mut window, "fix-scroll");
    assert!(note(&mut window).starts_with("Uses the existing branch fix-scroll."));

    type_name(&mut window, "taken");
    assert!(note(&mut window).contains("taken-2, because the usual folder"));

    type_name(&mut window, "command-alerts");
    assert!(note(&mut window).starts_with("Opens the worktree you already have."));
    assert_eq!(button(&mut window), ("Open tab".into(), true));
}

#[gpui::test]
fn a_name_that_can_not_be_used_says_why(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    let pane = window.focused_pane();
    open_dialog(&mut window);

    assert_refused(&mut window, " ", "Type a branch name.");
    assert_refused(&mut window, "two words", "Use letters");
    assert_refused(&mut window, "windows-arm", "only on the remote");
    assert_refused(&mut window, "Fix-Scroll", "differ only in capitals");
    assert_refused(&mut window, "main/more", "beside the branch main");
    assert_refused(&mut window, "old-experiment", "is gone");
    window.receive(repository_event(pane, place_in_worktree("elsewhere")));
    assert_refused(&mut window, "main", "belongs to the main folder");
}

#[gpui::test]
fn a_worktree_that_is_open_is_shown(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    let first_pane = window.focused_pane();
    window.receive(repository_event(
        first_pane,
        place_in_worktree("command-alerts"),
    ));
    window.press_shortcut(ShortcutAction::NewTerminal);
    let second_pane = window.focused_pane();
    window.receive(repository_event(second_pane, main_checkout()));
    open_dialog(&mut window);

    type_name(&mut window, "command-alerts");
    assert_eq!(note(&mut window), "command-alerts is already open.");
    assert_eq!(button(&mut window), ("Show it".into(), true));
    window.press("enter");

    assert_eq!(window.focused_pane(), first_pane);
    assert!(window.accessible("Dialog", DIALOG).is_none());
    assert_eq!(wanted_worktree(&window), None);
}

#[gpui::test]
fn cancel_and_escape_make_nothing(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);

    open_dialog(&mut window);
    window.click("Cancel");
    assert!(window.accessible("Dialog", DIALOG).is_none());
    open_dialog(&mut window);
    window.press("escape");

    assert!(window.accessible("Dialog", DIALOG).is_none());
    assert_eq!(wanted_worktree(&window), None);
    assert!(!has_asked_for(&window, &WorktreeRequest::StopCreating));
}

#[gpui::test]
fn cancelling_a_creation_stops_git(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    open_dialog(&mut window);
    window.press("enter");

    window.click("Cancel");

    assert!(has_asked_for(&window, &WorktreeRequest::StopCreating));
    fail_with(&mut window, WorktreeProblem::Stopped);
    assert!(window.accessible("Dialog", DIALOG).is_none());
    assert_eq!(window.workspace().layout().tabs.len(), 1);
}

#[gpui::test]
fn a_worktree_that_was_ready_too_soon_to_cancel_is_mentioned(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    open_dialog(&mut window);
    window.press("enter");
    window.press("escape");

    finish_creation(&mut window, worktree_folder(SUGGESTED_NAME));

    assert_eq!(window.workspace().layout().tabs.len(), 1);
    let text = window.application.read_with(window.cx, |application, _| {
        application.feedback().unwrap().text()
    });
    assert_eq!(text, "quiet-otter was ready before it could be cancelled");
}

#[gpui::test]
fn a_failure_keeps_the_name_and_can_be_tried_again(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    open_dialog(&mut window);
    type_name(&mut window, "my-idea");
    window.press("enter");

    fail_with(&mut window, WorktreeProblem::Refused);
    assert_eq!(note(&mut window), "Couldn't create the worktree.");
    assert_eq!(button(&mut window), ("Try again".into(), true));
    window.click(MAIN_BUTTON);
    assert_eq!(note(&mut window), "Creating the worktree.");
    assert_eq!(wanted_worktree(&window).unwrap().name, "my-idea");

    fail_with(&mut window, WorktreeProblem::NameNotFree);
    let changed = WorktreeOverview {
        local_branches: vec!["main".into(), "my-idea".into()],
        ..overview()
    };
    answer_with(&mut window, changed);
    window.cx.simulate_input("s");
    type_name(&mut window, "my-idea");
    assert!(note(&mut window).starts_with("Uses the existing branch"));
}

#[gpui::test]
fn a_repository_that_can_not_be_read_says_why(cx: &mut TestAppContext) {
    let problems = [
        (WorktreeProblem::GitMissing, "isn't installed"),
        (WorktreeProblem::DeveloperToolsMissing, "xcode-select"),
        (WorktreeProblem::NoAnswer, "didn't answer"),
        (WorktreeProblem::NoCommits, "no commits yet"),
        (WorktreeProblem::FolderNotMade, "in Settings"),
    ];
    let mut window = window_in_a_repository(cx);
    for (problem, reason) in problems {
        choose_in_new_tab_menu(&mut window, "New worktree");
        let place = main_checkout();
        let event = WorktreeEvent::OverviewNotRead { place, problem };
        window.receive(Event::Worktrees(event));

        let text = window.application.read_with(window.cx, |application, _| {
            application.feedback().unwrap().text()
        });
        assert!(text.contains(reason), "{text}");
        assert!(window.accessible("Dialog", DIALOG).is_none());
    }
}

#[gpui::test]
fn shortcuts_rest_while_the_dialog_is_open(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    open_dialog(&mut window);

    window.press_shortcut(ShortcutAction::NewTerminal);

    assert_eq!(window.workspace().layout().tabs.len(), 1);
}

#[gpui::test]
fn a_question_takes_the_place_of_the_dialog(cx: &mut TestAppContext) {
    use crate::support::sample_events::agent_event;
    use omegaterm_app::application::state::Application;
    use omegaterm_engine::contract::agents::AgentStatus;

    let mut window = window_in_a_repository(cx);
    let pane = window.focused_pane();
    window.receive(agent_event(pane, AgentStatus::Working));
    open_dialog(&mut window);
    window.press("enter");

    window.change(Application::quit_when_agreed);

    assert!(has_asked_for(&window, &WorktreeRequest::StopCreating));
    assert!(window.accessible("Dialog", DIALOG).is_none());
    window.click("Cancel");
    window.press_shortcut(ShortcutAction::NewTerminal);
    assert_eq!(window.workspace().layout().tabs.len(), 2);
    assert!(!window.has_sent(|request| matches!(request, Request::StopAllPanes)));
}
