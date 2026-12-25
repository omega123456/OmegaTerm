use gpui::TestAppContext;
use omegaterm_engine::contract::worktrees::WorktreeRequest;

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

use super::support::{
    choose_in_tab_menu, has_asked_for, main_checkout, repository_event, window_in_a_repository,
};

const NEW_TAB: &str = "New worktree";
const SPLITS: [&str; 2] = [
    "Split right in a new worktree",
    "Split down in a new worktree",
];

fn can_be_chosen(window: &mut WindowTester<'_>, item: &str) -> bool {
    window
        .accessible("MenuItem", item)
        .is_some_and(|item| item.can_be_clicked())
}

fn asks_for_an_overview(window: &WindowTester<'_>) -> bool {
    has_asked_for(window, &WorktreeRequest::ReadOverview(main_checkout()))
}

#[gpui::test]
fn outside_a_repository_nothing_can_be_chosen(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let tab = window.shown_tab().id;

    window.click("new-tab-menu");
    assert!(!can_be_chosen(&mut window, NEW_TAB));
    window.press("escape");

    window.right_click(&format!("tab-{}", tab.number()));
    for item in [NEW_TAB, SPLITS[0], SPLITS[1]] {
        assert!(!can_be_chosen(&mut window, item));
    }
}

#[gpui::test]
fn the_menu_of_a_tab_makes_a_worktree_too(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);

    choose_in_tab_menu(&mut window, NEW_TAB);

    assert!(asks_for_an_overview(&window));
}

#[gpui::test]
fn a_tab_with_several_panes_leaves_the_splits_to_its_panes(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    let left = window.focused_pane();
    window.split_to_the_right();
    let tab = window.shown_tab().id;

    window.right_click(&format!("tab-{}", tab.number()));
    assert!(window.accessible("MenuItem", SPLITS[0]).is_none());
    window.press("escape");
    window.click(&format!("pane-more-{left}"));
    window.choose_in_menu(SPLITS[1]);

    assert!(asks_for_an_overview(&window));
}

#[gpui::test]
fn a_split_without_room_can_not_be_chosen(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    window.split_to_the_right();
    window.split_to_the_right();
    let narrow = window.focused_pane();
    window.receive(repository_event(narrow, main_checkout()));

    window.click(&format!("pane-more-{narrow}"));

    assert!(!can_be_chosen(&mut window, SPLITS[0]));
    assert!(can_be_chosen(&mut window, SPLITS[1]));
}
