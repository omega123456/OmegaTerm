use gpui::{TestAppContext, px, size};
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::remembered_state::{RememberRequest, WorktreeGrouping};
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::contract::worktrees::{
    BranchEnd, CheckedWorktree, RemovalProblem, WorktreeContents, WorktreeEntry, WorktreeEvent,
    WorktreeLock, WorktreeProblem, WorktreeRequest, WorktreeState,
};

use crate::support::window_tester::WindowTester;

use super::support::{
    another_checkout, another_worktree, answer_list, check_shows, choose_in_new_tab_menu, clean,
    enter_worktree, finish_removal, has_asked_for, latest_list_request, list_round, main_checkout,
    refuse_removal, wanted_removal, window_in_a_repository, with_changes, worktree,
};

fn list_shows(window: &mut WindowTester<'_>, worktrees: Vec<WorktreeEntry>) {
    choose_in_new_tab_menu(window, "Clean up worktrees");
    let place = main_checkout();
    let WorktreeRequest::ReadListsFor { places, .. } = latest_list_request(window) else {
        unreachable!();
    };
    assert_eq!(places, std::slice::from_ref(&place));
    let main = WorktreeEntry {
        is_main: true,
        ..worktree("main")
    };
    let worktrees = [vec![main], worktrees].concat();
    answer_list(window, WorktreeEvent::ListRead { place, worktrees });
}

fn is_list_open(window: &mut WindowTester<'_>) -> bool {
    window.is_on_screen("close-worktrees")
}

fn row(window: &WindowTester<'_>, name: &str) -> (String, Option<&'static str>) {
    window.application.read_with(window.cx, |application, _| {
        let list = application.worktree_list().unwrap();
        let mut rows = list.projects[0].rows().iter();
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
        ("ahead", "1 commit not in main", Some("Remove")),
        ("clean", "Clean, everything in main", Some("Remove")),
        ("loose", "2 commits on no branch", Some("Remove")),
        ("gone", "Folder missing", Some("Forget")),
        ("locked", "Locked by git. Unlock it in a shell first.", None),
        ("silent", "Git didn't answer", Some("Check again")),
    ] {
        assert_eq!(row(&window, name), (note.into(), action), "{name}");
    }
    window.go_to_with_tab_key("Check again, silent, omegaTerm");
    window.press("enter");
    assert_eq!(row(&window, "silent"), ("Checking…".into(), None));
}

#[gpui::test]
fn the_list_comes_back_after_a_removal(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    list_shows(&mut window, vec![worktree("one"), worktree("two")]);
    check_shows(&mut window, "one", WorktreeState::Checked(clean()));

    window.click("Remove…: one");
    assert!(!has_asked_for(&window, &WorktreeRequest::StopReadingLists));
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
        window.click("Review…: one");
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

    window.click("Go to pane: one");

    assert!(!is_list_open(&mut window));
    assert!(has_asked_for(&window, &WorktreeRequest::StopReadingLists));
    assert_eq!(window.focused_pane(), pane);
}

#[gpui::test]
fn closing_the_list_gives_the_keyboard_back(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);

    list_shows(&mut window, Vec::new());
    window.click("close-worktrees");
    assert!(has_asked_for(&window, &WorktreeRequest::StopReadingLists));
    assert!(!is_list_open(&mut window));
    assert!(window.has_keyboard_on("Terminal"));
    list_shows(&mut window, vec![worktree("one")]);
    window.press("escape");

    assert!(!is_list_open(&mut window));
    assert!(window.has_keyboard_on("Terminal"));
}

#[gpui::test]
fn search_and_scroll_survive_cancelling_and_confirming(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    const MATCHES: usize = 24;
    let mut rows: Vec<_> = (0..MATCHES)
        .map(|number| worktree(&format!("match-{number:02}")))
        .collect();
    rows.push(worktree("elsewhere"));
    let name = format!("match-{:02}", MATCHES - 1);
    list_shows(&mut window, rows);
    for number in 0..MATCHES {
        check_shows(
            &mut window,
            &format!("match-{number:02}"),
            WorktreeState::Checked(clean()),
        );
    }
    assert!(window.has_keyboard_on("Search worktrees"));
    window.type_instead("MATCH");
    window.press("end");
    let button = format!("Remove…: {name}");
    let before = window.place_of(&button);

    window.click(&button);
    check_shows(&mut window, &name, WorktreeState::Checked(clean()));
    window.click("Keep it");
    assert!(is_list_open(&mut window));
    assert_eq!(window.place_of(&button), before);
    assert!(!window.is_on_screen("worktree-elsewhere"));

    window.click(&button);
    check_shows(&mut window, &name, WorktreeState::Checked(clean()));
    window.click("Remove worktree");
    finish_removal(&mut window, BranchEnd::Kept);
    assert!(is_list_open(&mut window));
    assert!(!window.is_on_screen("worktree-elsewhere"));
    let last = format!("worktree-match-{:02}", MATCHES - 2);
    let rows = window.place_of("worktree-list");
    assert!(window.place_of(&last).bottom() <= rows.bottom());
}

#[gpui::test]
fn the_same_branch_name_in_another_project_uses_that_project(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    window.press_shortcut(ShortcutAction::NewTerminal);
    let pane = window.focused_pane();
    let other = another_checkout();
    window.receive(super::support::repository_event(pane, other.clone()));
    choose_in_new_tab_menu(&mut window, "Clean up worktrees");
    let first = worktree("otter");
    let second = another_worktree("otter");
    for (place, entry) in [(main_checkout(), first), (other.clone(), second.clone())] {
        answer_list(
            &mut window,
            WorktreeEvent::ListRead {
                place,
                worktrees: vec![entry.clone()],
            },
        );
        answer_list(
            &mut window,
            WorktreeEvent::Checked(CheckedWorktree {
                worktree: entry,
                state: WorktreeState::Checked(clean()),
            }),
        );
    }
    window.go_to_with_tab_key("Remove…, otter, OtherProject");
    window.press("enter");
    let check = WorktreeRequest::Check {
        main_folder: other.main_folder,
        worktree: second,
    };
    assert!(has_asked_for(&window, &check));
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
    assert!(has_asked_for(&window, &WorktreeRequest::StopReadingLists));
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
fn projects_are_sorted_and_search_matches_names_without_case(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    window.press_shortcut(ShortcutAction::NewTerminal);
    let second = another_checkout();
    let pane = window.focused_pane();
    window.receive(super::support::repository_event(pane, second.clone()));
    choose_in_new_tab_menu(&mut window, "Clean up worktrees");
    let first_worktrees = vec![worktree("otter"), worktree("seal")];
    let other_worktrees = vec![another_worktree("otter"), another_worktree("Ant")];
    answer_list(
        &mut window,
        WorktreeEvent::ListRead {
            place: main_checkout(),
            worktrees: first_worktrees,
        },
    );
    answer_list(
        &mut window,
        WorktreeEvent::ListRead {
            place: second,
            worktrees: other_worktrees,
        },
    );
    window.application.read_with(window.cx, |application, _| {
        let list = application.worktree_list().unwrap();
        assert_eq!(list.projects[0].place.project, "OtherProject");
        let names: Vec<_> = list.projects[0]
            .rows()
            .iter()
            .map(|row| row.worktree.shown_name())
            .collect();
        assert_eq!(names, ["Ant", "otter"]);
        assert_eq!(list.count_text(), "4 worktrees, 4 still being checked");
    });

    for (query, count) in [
        ("OTTER", "2 of 4 worktrees"),
        ("otherPROJECT", "2 of 4 worktrees"),
        ("MISSING", "0 of 4 worktrees"),
    ] {
        window.change(|application, cx| application.search_worktrees(query, cx));
        window.application.read_with(window.cx, |application, _| {
            assert_eq!(application.worktree_list().unwrap().count_text(), count);
        });
    }
}

#[gpui::test]
fn an_old_list_does_not_fill_a_new_dialog(cx: &mut TestAppContext) {
    use omegaterm_app::application::worktrees::list::ProjectState;

    let mut window = window_in_a_repository(cx);
    choose_in_new_tab_menu(&mut window, "Clean up worktrees");
    assert!(is_list_open(&mut window));
    let old_round = list_round(&window);
    window.press("escape");
    assert!(has_asked_for(&window, &WorktreeRequest::StopReadingLists));
    choose_in_new_tab_menu(&mut window, "Clean up worktrees");

    let answer = WorktreeEvent::ListRead {
        place: main_checkout(),
        worktrees: vec![worktree("old")],
    };
    window.receive(Event::WorktreeListAnswer {
        round: old_round,
        answer,
    });
    window.application.read_with(window.cx, |application, _| {
        let list = application.worktree_list().unwrap();
        assert_eq!(list.projects[0].state, ProjectState::Reading);
    });

    answer_list(
        &mut window,
        WorktreeEvent::ListRead {
            place: main_checkout(),
            worktrees: vec![worktree("new")],
        },
    );
    assert!(window.is_on_screen("worktree-new"));
    assert!(!window.is_on_screen("worktree-old"));
}

#[gpui::test]
fn cleanup_is_available_when_another_tab_is_in_a_repository(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    window.press_shortcut(ShortcutAction::NewTerminal);
    list_shows(&mut window, vec![worktree("first")]);
    assert!(is_list_open(&mut window));
}

#[gpui::test]
fn selection_follows_its_worktree_when_git_answers_and_the_grouping_changes(
    cx: &mut TestAppContext,
) {
    let mut window = window_in_a_repository(cx);
    list_shows(&mut window, vec![worktree("alpha"), worktree("zulu")]);
    assert!(window.has_keyboard_on("Search worktrees"));
    window.press("down");
    check_shows(&mut window, "zulu", WorktreeState::Checked(clean()));
    window.click("Group by: Project");
    check_shows(&mut window, "alpha", WorktreeState::Checked(clean()));

    assert!(window.has_sent(|request| {
        *request == Request::Remember(RememberRequest::WorktreeGrouping(WorktreeGrouping::Project))
    }));
    let selected = window
        .accessible("ListBoxOption", "zulu, Clean, everything in main")
        .unwrap();
    assert_eq!(selected.state("selected"), &serde_json::Value::Bool(true));
    window.go_to_with_tab_key("Search worktrees");
    window.press("enter");
    let check = WorktreeRequest::Check {
        main_folder: main_checkout().main_folder,
        worktree: worktree("zulu"),
    };
    assert!(has_asked_for(&window, &check));
}

#[gpui::test]
fn row_actions_and_filters_fit_at_the_smallest_window_width(cx: &mut TestAppContext) {
    const SMALLEST_WIDTH: f32 = 420.0;
    const WINDOW_HEIGHT: f32 = 480.0;
    let mut window = window_in_a_repository(cx);
    window
        .cx
        .simulate_resize(size(px(SMALLEST_WIDTH), px(WINDOW_HEIGHT)));
    list_shows(
        &mut window,
        vec![worktree("a-long-worktree-name-with-changes")],
    );
    check_shows(
        &mut window,
        "a-long-worktree-name-with-changes",
        WorktreeState::Checked(with_changes()),
    );

    let dialog = window.place_of("dialog-0");
    for selector in [
        "Worktrees shown: Other",
        "Review…: a-long-worktree-name-with-changes",
        "close-worktrees",
        "remove-all-clean",
    ] {
        let control = window.place_of(selector);
        assert!(
            dialog.contains(&control.center()),
            "{selector} must fit inside the dialog"
        );
        assert!(
            control.right() <= dialog.right(),
            "{selector} overflows the dialog"
        );
    }
}

#[gpui::test]
fn escape_clears_search_before_closing(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    list_shows(&mut window, vec![worktree("one"), worktree("two")]);
    window.type_instead("ONE");
    assert!(!window.is_on_screen("worktree-two"));

    window.press("escape");

    assert!(is_list_open(&mut window));
    assert!(window.is_on_screen("worktree-two"));
    assert!(window.has_keyboard_on("Search worktrees"));
    window.press("escape");
    assert!(!is_list_open(&mut window));
}

#[gpui::test]
fn a_list_that_can_not_be_read_says_why_and_can_be_retried(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    choose_in_new_tab_menu(&mut window, "Clean up worktrees");

    answer_list(
        &mut window,
        WorktreeEvent::ListNotRead {
            place: main_checkout(),
            problem: WorktreeProblem::NoAnswer,
        },
    );

    assert!(is_list_open(&mut window));
    window.application.read_with(window.cx, |application, _| {
        use omegaterm_app::application::worktrees::list::ProjectState;
        let list = application.worktree_list().unwrap();
        assert_eq!(
            list.projects[0].state,
            ProjectState::NotRead(WorktreeProblem::NoAnswer)
        );
    });

    window.click("Check again: omegaTerm");
    let retry = WorktreeRequest::RetryListFor {
        round: list_round(&window),
        place: main_checkout(),
    };
    assert!(has_asked_for(&window, &retry));
    answer_list(
        &mut window,
        WorktreeEvent::ListRead {
            place: main_checkout(),
            worktrees: vec![worktree("found")],
        },
    );
    assert!(window.is_on_screen("worktree-found"));
}
