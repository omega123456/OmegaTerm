use gpui::TestAppContext;
use omegaterm_app::application::questions::Question;
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::contract::worktrees::{
    BranchEnd, RemovalProblem, WorktreeContents, WorktreeRequest, WorktreeState,
};

use crate::support::sample_events::agent_event;
use crate::support::window_tester::WindowTester;

use super::support::{
    check_shows, choose_in_tab_menu, clean, enter_worktree, finish_removal, note_of,
    refuse_removal, wanted_removal, window_in_a_worktree, with_changes, worktree_folder,
};

const NAME: &str = "quiet-otter";
const REMOVE_TAB: &str = "Close and remove worktree";
const REMOVE_PANE: &str = "Close pane and remove worktree";

fn question(window: &WindowTester<'_>) -> Question {
    window
        .application
        .read_with(window.cx, |application, _| application.question().cloned())
        .unwrap()
}

fn has_question(window: &WindowTester<'_>) -> bool {
    window
        .application
        .read_with(window.cx, |application, _| application.question().is_some())
}

fn ask_about(window: &mut WindowTester<'_>, state: WorktreeState) {
    choose_in_tab_menu(window, REMOVE_TAB);
    check_shows(window, NAME, state);
}

fn says(question: &Question, text: &str) -> bool {
    question.notes.iter().any(|note| note.contains(text))
}

fn has_item(window: &mut WindowTester<'_>, item: &str) -> bool {
    window.accessible("MenuItem", item).is_some()
}

#[gpui::test]
fn a_clean_worktree_goes_with_its_pane_and_can_not_be_reopened(cx: &mut TestAppContext) {
    let mut window = window_in_a_worktree(NAME, cx);
    let pane = window.focused_pane();

    ask_about(&mut window, WorktreeState::Checked(clean()));
    let title = "Remove \"quiet-otter\"?";
    assert!(window.accessible("AlertDialog", title).is_some());
    assert!(says(
        &question(&window),
        "including ignored files such as .env"
    ));
    window.click("Remove worktree");

    let wanted = wanted_removal(&window).unwrap();
    assert_eq!(wanted.worktree.folder, worktree_folder(NAME));
    assert_eq!(wanted.panes, [pane]);
    assert!(!wanted.is_forced);
    assert!(!wanted.deletes_branch);
    assert_eq!(window.workspace().just_closed(), None);
    assert_ne!(window.focused_pane(), pane);
    finish_removal(&mut window, BranchEnd::Kept);
    assert_eq!(note_of(&window).as_deref(), Some("quiet-otter removed"));
}

#[gpui::test]
fn the_branch_goes_only_when_the_box_is_ticked(cx: &mut TestAppContext) {
    let mut window = window_in_a_worktree(NAME, cx);

    ask_about(&mut window, WorktreeState::Checked(clean()));
    window.click("question-choice");
    window.click("Remove worktree");

    assert!(wanted_removal(&window).unwrap().deletes_branch);
    finish_removal(&mut window, BranchEnd::KeptByGit);
    assert!(note_of(&window).unwrap().contains("git kept the branch"));
}

#[gpui::test]
fn commits_that_are_not_in_main_keep_the_branch(cx: &mut TestAppContext) {
    let mut window = window_in_a_worktree(NAME, cx);
    let contents = WorktreeContents {
        commits_not_in_main: 2,
        ..clean()
    };

    ask_about(&mut window, WorktreeState::Checked(contents));

    assert!(!window.is_on_screen("question-choice"));
    let note = "Branch quiet-otter has 2 commits that aren't in main. The branch is kept";
    assert!(says(&question(&window), note));
}

#[gpui::test]
fn uncommitted_changes_are_listed_and_need_force(cx: &mut TestAppContext) {
    let mut window = window_in_a_worktree(NAME, cx);
    let pane = window.focused_pane();
    window.receive(agent_event(pane, AgentStatus::Working));

    ask_about(&mut window, WorktreeState::Checked(with_changes()));

    let title = "Remove \"quiet-otter\" and lose 2 changed files?";
    assert!(window.accessible("AlertDialog", title).is_some());
    for file in ["src/tab_bar.rs", "notes.md"] {
        assert!(window.is_on_screen(&format!("changed: {file}")));
    }
    assert!(says(&question(&window), "This also stops 1 agent."));
    window.click("Force remove");
    assert!(wanted_removal(&window).unwrap().is_forced);
}

#[gpui::test]
fn commits_on_no_branch_and_submodules_need_force_too(cx: &mut TestAppContext) {
    let mut window = window_in_a_worktree(NAME, cx);
    let contents = WorktreeContents {
        commits_on_no_branch: 1,
        has_submodules: true,
        ..clean()
    };

    ask_about(&mut window, WorktreeState::Checked(contents));

    let asked = question(&window);
    assert_eq!(asked.title, "Remove \"quiet-otter\" and lose 1 commit?");
    assert!(says(&asked, "1 commit is on no branch"));
    assert!(says(&asked, "It has submodules."));
    assert_eq!(asked.answers.confirm, "Force remove");
}

#[gpui::test]
fn a_running_agent_is_named_in_the_question(cx: &mut TestAppContext) {
    let mut window = window_in_a_worktree(NAME, cx);
    let pane = window.focused_pane();
    window.receive(agent_event(pane, AgentStatus::NeedsYou));

    ask_about(&mut window, WorktreeState::Checked(clean()));

    let title = "Remove \"quiet-otter\" and stop 1 agent?";
    assert!(window.accessible("AlertDialog", title).is_some());
    window.click("Keep open");
    assert_eq!(wanted_removal(&window), None);
    assert_eq!(window.focused_pane(), pane);
}

#[gpui::test]
fn every_pane_in_the_worktree_closes(cx: &mut TestAppContext) {
    let mut window = window_in_a_worktree(NAME, cx);
    let first = window.focused_pane();
    window.press_shortcut(ShortcutAction::NewTerminal);
    enter_worktree(&mut window, NAME);
    let second = window.focused_pane();

    ask_about(&mut window, WorktreeState::Checked(clean()));
    assert!(says(
        &question(&window),
        "It's open in 2 panes. All of them close."
    ));
    window.click("Remove worktree");

    assert_eq!(wanted_removal(&window).unwrap().panes, [first, second]);
}

#[gpui::test]
fn a_tab_with_two_worktrees_offers_it_only_for_each_pane(cx: &mut TestAppContext) {
    let mut window = window_in_a_worktree(NAME, cx);
    let left = window.focused_pane();
    window.split_to_the_right();
    enter_worktree(&mut window, "amber-finch");
    let tab = window.shown_tab().id;

    window.right_click(&format!("tab-{tab}"));
    assert!(!has_item(&mut window, REMOVE_TAB));
    window.press("escape");
    window.click(&format!("pane-more-{left}"));
    window.choose_in_menu(REMOVE_PANE);
    check_shows(&mut window, NAME, WorktreeState::Checked(clean()));
    window.click("Remove worktree");

    assert_eq!(wanted_removal(&window).unwrap().panes, [left]);
    assert_eq!(window.shown_tab().id, tab);
}

#[gpui::test]
fn the_main_folder_can_not_be_removed(cx: &mut TestAppContext) {
    let mut window = super::support::window_in_a_repository(cx);
    let tab = window.shown_tab().id;

    window.right_click(&format!("tab-{tab}"));

    assert!(has_item(&mut window, "Close tab"));
    assert!(!has_item(&mut window, REMOVE_TAB));
}

#[gpui::test]
fn without_an_answer_from_git_nothing_can_be_forced(cx: &mut TestAppContext) {
    let mut window = window_in_a_worktree(NAME, cx);

    ask_about(&mut window, WorktreeState::Unknown);
    assert_eq!(question(&window).title, "Can't check \"quiet-otter\"");
    assert!(!window.is_on_screen("Force remove"));
    window.click("Check again");
    check_shows(&mut window, NAME, WorktreeState::Locked);
    assert_eq!(question(&window).title, "Can't remove \"quiet-otter\"");
    assert!(says(&question(&window), "Unlock it in a shell"));
    window.press("escape");

    assert_eq!(wanted_removal(&window), None);
    assert!(!has_question(&window));
}

#[gpui::test]
fn changes_made_while_the_panes_closed_are_asked_about(cx: &mut TestAppContext) {
    let mut window = window_in_a_worktree(NAME, cx);
    ask_about(&mut window, WorktreeState::Checked(clean()));
    window.click("Remove worktree");

    refuse_removal(&mut window, RemovalProblem::HasNewChanges(with_changes()));
    assert_eq!(question(&window).changed_files.len(), 2);
    window.click("Force remove");
    assert!(wanted_removal(&window).unwrap().is_forced);

    refuse_removal(&mut window, RemovalProblem::Refused);
    assert!(says(&question(&window), "may still be using a file"));
    window.click("Try again");
    let checks = window
        .requests
        .all()
        .into_iter()
        .filter(|request| matches!(request, Request::Worktrees(WorktreeRequest::Check { .. })));
    assert_eq!(checks.count(), 2);
}

#[gpui::test]
fn a_problem_is_only_a_note_while_another_question_is_open(cx: &mut TestAppContext) {
    use omegaterm_app::application::state::Application;

    let mut window = window_in_a_worktree(NAME, cx);
    window.press_shortcut(ShortcutAction::NewTerminal);
    let other = window.focused_pane();
    window.receive(agent_event(other, AgentStatus::Working));
    window.press_shortcut(ShortcutAction::PreviousTab);
    ask_about(&mut window, WorktreeState::Checked(clean()));
    window.click("Remove worktree");
    window.change(Application::quit_when_agreed);

    refuse_removal(&mut window, RemovalProblem::NoAnswer);

    assert_eq!(question(&window).answers.confirm, "Quit and stop");
    let note = note_of(&window);
    assert_eq!(note.as_deref(), Some("quiet-otter was not removed"));
}

#[gpui::test]
fn a_worktree_whose_folder_is_gone_closes_its_panes_only_when_agreed(cx: &mut TestAppContext) {
    let mut window = window_in_a_worktree(NAME, cx);
    let pane = window.focused_pane();
    window.receive(agent_event(pane, AgentStatus::Working));

    ask_about(&mut window, WorktreeState::FolderMissing);
    assert_eq!(wanted_removal(&window), None);
    window.click("Remove and stop");

    assert_eq!(wanted_removal(&window).unwrap().panes, [pane]);
}

#[gpui::test]
fn closing_an_agent_says_that_the_worktree_stays(cx: &mut TestAppContext) {
    let mut window = window_in_a_worktree(NAME, cx);
    let pane = window.focused_pane();
    window.receive(agent_event(pane, AgentStatus::Working));

    window.press_shortcut(ShortcutAction::CloseTab);

    let note = "The worktree and its branch stay on disk.";
    assert_eq!(question(&window).notes, [note]);
}
