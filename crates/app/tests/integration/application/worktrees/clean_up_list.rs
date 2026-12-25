use gpui::TestAppContext;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::contract::worktrees::{
    BranchEnd, RemovalProblem, WorktreeContents, WorktreeEntry, WorktreeEvent, WorktreeLock,
    WorktreeProblem, WorktreeRequest, WorktreeState,
};

use crate::support::window_tester::WindowTester;

use super::support::{
    check_shows, choose_in_new_tab_menu, clean, enter_worktree, finish_removal, has_asked_for,
    main_checkout, note_of, refuse_removal, wanted_removal, window_in_a_repository, with_changes,
    worktree,
};

const LIST: &str = "Worktrees of omegaTerm";

fn list_shows(window: &mut WindowTester<'_>, worktrees: Vec<WorktreeEntry>) {
    choose_in_new_tab_menu(window, "Clean up worktrees");
    let place = main_checkout();
    assert!(has_asked_for(
        window,
        &WorktreeRequest::ReadList(place.clone())
    ));
    let main = WorktreeEntry {
        is_main: true,
        ..worktree("main")
    };
    let worktrees = [vec![main], worktrees].concat();
    window.receive(Event::Worktrees(WorktreeEvent::ListRead {
        place,
        worktrees,
    }));
}

fn is_list_open(window: &mut WindowTester<'_>) -> bool {
    window.accessible("Dialog", LIST).is_some()
}

fn row(window: &WindowTester<'_>, name: &str) -> (String, Option<&'static str>) {
    window.application.read_with(window.cx, |application, _| {
        let list = application.worktree_list().unwrap();
        let mut rows = list.rows.iter();
        let row = rows.find(|row| row.worktree.shown_name() == name).unwrap();
        let text = row.text(&application.panes_in_working_copy(&row.worktree.folder));
        (text.note, text.action.map(|action| action.label()))
    })
}

#[gpui::test]
fn rows_appear_at_once_and_get_their_state_one_by_one(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    window.press_shortcut(ShortcutAction::NewTerminal);
    enter_worktree(&mut window, "open-one");
    window.press_shortcut(ShortcutAction::PreviousTab);
    let names = [
        "open-one", "changed", "ahead", "clean", "gone", "locked", "silent", "loose",
    ];
    list_shows(&mut window, names.map(worktree).into());
    assert!(is_list_open(&mut window));
    assert_eq!(row(&window, "clean"), ("Checking…".into(), None));

    let ahead = WorktreeContents {
        commits_not_in_main: 1,
        ..clean()
    };
    let loose = WorktreeContents {
        commits_on_no_branch: 2,
        ..clean()
    };
    for (name, state) in [
        ("changed", WorktreeState::Checked(with_changes())),
        ("ahead", WorktreeState::Checked(ahead)),
        ("clean", WorktreeState::Checked(clean())),
        ("loose", WorktreeState::Checked(loose)),
        ("gone", WorktreeState::FolderMissing),
        ("locked", WorktreeState::Locked),
        ("silent", WorktreeState::Unknown),
    ] {
        check_shows(&mut window, name, state);
    }

    for (name, note, action) in [
        ("open-one", "Open", Some("Show it")),
        ("changed", "2 changed files", Some("Remove")),
        ("ahead", "Clean, 1 commit not in main", Some("Remove")),
        ("clean", "Clean, everything in main", Some("Remove")),
        ("loose", "2 commits on no branch", Some("Remove")),
        ("gone", "Folder missing", Some("Forget")),
        ("locked", "Locked by git. Unlock it in a shell first.", None),
        ("silent", "Git didn't answer", Some("Check again")),
    ] {
        assert_eq!(row(&window, name), (note.into(), action), "{name}");
    }
    window.click("Check again: silent");
    assert_eq!(row(&window, "silent"), ("Checking…".into(), None));
}

#[gpui::test]
fn the_list_comes_back_after_a_removal(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    list_shows(&mut window, vec![worktree("one"), worktree("two")]);
    check_shows(&mut window, "one", WorktreeState::Checked(clean()));

    window.click("Remove: one");
    assert!(is_list_open(&mut window));
    check_shows(&mut window, "one", WorktreeState::Checked(clean()));
    assert!(!is_list_open(&mut window));
    window.click("Remove worktree");

    assert!(is_list_open(&mut window));
    assert_eq!(row(&window, "one"), ("Removing…".into(), None));
    finish_removal(&mut window, BranchEnd::Deleted);
    assert!(!window.is_on_screen("worktree-one"));
    assert!(window.is_on_screen("worktree-two"));
}

#[gpui::test]
fn the_list_comes_back_when_the_question_is_cancelled(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    list_shows(&mut window, vec![worktree("one")]);
    check_shows(&mut window, "one", WorktreeState::Checked(with_changes()));

    for way_out in ["escape", "enter"] {
        window.click("Remove: one");
        check_shows(&mut window, "one", WorktreeState::Checked(with_changes()));
        assert!(!is_list_open(&mut window));
        window.go_to_with_tab_key("Keep it");
        window.press(way_out);
        assert!(is_list_open(&mut window), "after {way_out}");
    }

    assert_eq!(wanted_removal(&window), None);
}

#[gpui::test]
fn a_missing_folder_is_forgotten_without_a_question(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    list_shows(&mut window, vec![worktree("gone")]);
    check_shows(&mut window, "gone", WorktreeState::FolderMissing);

    window.click("Forget: gone");
    check_shows(&mut window, "gone", WorktreeState::FolderMissing);

    assert!(!wanted_removal(&window).unwrap().is_forced);
    refuse_removal(&mut window, RemovalProblem::Refused);
    window.click("Keep it");
    assert_eq!(row(&window, "gone").1, Some("Check again"));
}

#[gpui::test]
fn an_open_worktree_is_shown(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    window.press_shortcut(ShortcutAction::NewTerminal);
    enter_worktree(&mut window, "one");
    let pane = window.focused_pane();
    window.press_shortcut(ShortcutAction::PreviousTab);
    list_shows(&mut window, vec![worktree("one")]);

    window.click("Show it: one");

    assert!(!is_list_open(&mut window));
    assert_eq!(window.focused_pane(), pane);
}

#[gpui::test]
fn closing_the_list_gives_the_keyboard_back(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);

    list_shows(&mut window, Vec::new());
    window.click("close-worktrees");
    assert!(!is_list_open(&mut window));
    assert!(window.has_keyboard_on("Terminal"));
    list_shows(&mut window, vec![worktree("one")]);
    window.press("escape");

    assert!(!is_list_open(&mut window));
    assert!(window.has_keyboard_on("Terminal"));
}

#[gpui::test]
fn another_question_closes_the_list(cx: &mut TestAppContext) {
    use crate::support::sample_events::agent_event;
    use omegaterm_engine::contract::agents::AgentStatus;

    let mut window = window_in_a_repository(cx);
    let pane = window.focused_pane();
    window.receive(agent_event(pane, AgentStatus::Working));
    list_shows(&mut window, vec![worktree("one")]);

    window.change(Application::quit_when_agreed);
    window.click("Cancel");

    assert!(!is_list_open(&mut window));
}

#[gpui::test]
fn a_worktree_that_is_being_made_waits(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    let new = WorktreeEntry {
        lock: Some(WorktreeLock::BeingMade),
        ..worktree("new")
    };
    list_shows(&mut window, vec![new]);

    check_shows(&mut window, "new", WorktreeState::Locked);

    assert_eq!(row(&window, "new"), ("Being created".into(), None));
}

#[gpui::test]
fn a_list_that_can_not_be_read_says_why(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    choose_in_new_tab_menu(&mut window, "Clean up worktrees");

    window.receive(Event::Worktrees(WorktreeEvent::ListNotRead {
        place: main_checkout(),
        problem: WorktreeProblem::NoAnswer,
    }));

    assert_eq!(note_of(&window).as_deref(), Some("git didn't answer."));
    assert!(!is_list_open(&mut window));
}
