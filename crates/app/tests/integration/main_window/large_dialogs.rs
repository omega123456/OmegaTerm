use gpui::{Pixels, Size, TestAppContext, px, size};
use jiff::civil::datetime;
use omegaterm_app::application::open_list::OpenList;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::settings::{LookSettings, Settings};
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::contract::stored_layouts::Snapshots;
use omegaterm_engine::contract::worktrees::{CheckedWorktree, WorktreeEvent, WorktreeState};

use crate::application::worktrees::support::{
    another_checkout, another_worktree, answer_list, check_shows, choose_in_new_tab_menu,
    choose_in_tab_menu, clean, enter_worktree, list_round, main_checkout, open_dialog,
    repository_event, window_with, with_changes, worktree,
};
use crate::stored_layouts::support::{layout_with_tabs, saved, snapshot};
use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

const LARGEST_ZOOM: u16 = 200;
const WORKTREES_PER_PROJECT: usize = 50;
const USUAL_WINDOW: Size<Pixels> = size(px(1100.0), px(660.0));
const MANY_NAMES: [&str; 12] = [
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
    "twelve",
];

fn large_window(cx: &mut TestAppContext) -> WindowTester<'_> {
    let look = LookSettings {
        app_zoom: LARGEST_ZOOM,
        ..LookSettings::default()
    };
    let settings = Settings {
        look,
        ..Settings::default()
    };
    let setup = SampleSetup {
        settings,
        ..SampleSetup::default()
    };
    let window = window_with(setup, cx);
    window.cx.update(|_, cx| cx.set_reduce_motion(true));
    window.cx.simulate_resize(USUAL_WINDOW);
    window
}

fn assert_inside_the_window(window: &mut WindowTester<'_>, selector: &str) {
    let place = window.place_of(selector);
    let starts_inside = place.left() >= px(0.0) && place.top() >= px(0.0);
    let ends_inside = place.right() <= USUAL_WINDOW.width && place.bottom() <= USUAL_WINDOW.height;
    assert!(starts_inside && ends_inside, "{selector} is at {place:?}");
}

#[gpui::test]
fn the_dialog_for_a_new_worktree_stays_inside_the_window(cx: &mut TestAppContext) {
    let mut window = large_window(cx);

    open_dialog(&mut window);

    assert_inside_the_window(&mut window, "Cancel");
    assert_inside_the_window(&mut window, "make-worktree");
}

#[gpui::test]
fn the_question_before_losing_changes_stays_inside_the_window(cx: &mut TestAppContext) {
    let mut window = large_window(cx);
    enter_worktree(&mut window, "quiet-otter");

    choose_in_tab_menu(&mut window, "Close and remove worktree");
    let state = WorktreeState::Checked(with_changes());
    check_shows(&mut window, "quiet-otter", state);

    assert_inside_the_window(&mut window, "Force remove");
}

fn long_worktree_names() -> impl DoubleEndedIterator<Item = String> {
    (0..WORKTREES_PER_PROJECT).map(|number| format!("copy-{number:02}"))
}

fn open_long_worktree_list(window: &mut WindowTester<'_>) {
    window.press_shortcut(ShortcutAction::NewTerminal);
    let pane = window.focused_pane();
    let place = another_checkout();
    window.receive(repository_event(pane, place.clone()));

    choose_in_new_tab_menu(window, "Clean up worktrees");
    answer_list(
        window,
        WorktreeEvent::ListRead {
            place,
            worktrees: long_worktree_names()
                .map(|name| another_worktree(&name))
                .collect(),
        },
    );
    answer_list(
        window,
        WorktreeEvent::ListRead {
            place: main_checkout(),
            worktrees: long_worktree_names().map(|name| worktree(&name)).collect(),
        },
    );
}

#[gpui::test]
fn a_long_list_of_worktrees_stays_inside_the_window(cx: &mut TestAppContext) {
    let mut window = large_window(cx);
    open_long_worktree_list(&mut window);
    let last = long_worktree_names().next_back().unwrap();
    check_shows(&mut window, &last, WorktreeState::Checked(clean()));

    assert_inside_the_window(&mut window, "close-worktrees");
    window.press("tab");
    assert!(window.has_keyboard_on("Search worktrees"));
    window.press("tab");
    let focus = window
        .element_with_keyboard()
        .map(|element| element.label().to_owned());
    assert_eq!(
        focus.as_deref(),
        Some(format!("Remove, {last}, omegaTerm").as_str())
    );
    assert_inside_the_window(&mut window, &format!("Remove: {last}"));
}

#[gpui::test]
fn the_question_with_a_hundred_worktrees_stays_inside_the_window(cx: &mut TestAppContext) {
    let mut window = large_window(cx);
    open_long_worktree_list(&mut window);
    let round = list_round(&window);
    let worktrees =
        long_worktree_names().flat_map(|name| [worktree(&name), another_worktree(&name)]);
    let answers = worktrees
        .map(|worktree| Event::WorktreeListAnswer {
            round,
            answer: WorktreeEvent::Checked(CheckedWorktree {
                worktree,
                state: WorktreeState::Checked(clean()),
            }),
        })
        .collect();
    window.change(|application, cx| application.receive_all(answers, cx));

    window.click("remove-all-clean");

    window.application.read_with(window.cx, |application, _| {
        assert_eq!(
            application.question().unwrap().title,
            "Remove 100 clean worktrees?"
        );
    });
    assert_inside_the_window(&mut window, "Keep them");
    assert_inside_the_window(&mut window, "Remove worktrees");
}

#[gpui::test]
fn long_lists_of_layouts_and_snapshots_stay_inside_the_window(cx: &mut TestAppContext) {
    let mut window = large_window(cx);
    let layouts = MANY_NAMES.map(|name| saved(name, layout_with_tabs(&[name])));
    let taken_on = |day| {
        snapshot(
            datetime(2026, 12, day, 9, 0, 0, 0),
            layout_with_tabs(&["one"]),
        )
    };
    let snapshots = Snapshots {
        manual: (1..=12).map(taken_on).collect(),
        ..Snapshots::default()
    };
    window.receive(Event::LayoutsChanged(layouts.into()));
    window.receive(Event::SnapshotsChanged(snapshots));

    let lists = [
        (OpenList::Layouts, "layouts-list"),
        (OpenList::Snapshots, "snapshots-list"),
    ];
    for (list, selector) in lists {
        window.change(|application, cx| application.switch_list(list, cx));
        assert_inside_the_window(&mut window, selector);
    }
}
