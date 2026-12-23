use gpui::{TestAppContext, point, px};
use omegaterm_engine::contract::layout::SplitTree;

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

const CLOSE_ENOUGH: f64 = 0.01;

fn first_share(window: &WindowTester<'_>) -> f64 {
    let SplitTree::Split(split) = window.shown_tab().splits else {
        panic!("the tab has only one pane");
    };
    split.first_share
}

fn has_share(window: &WindowTester<'_>, expected: f64) -> bool {
    (first_share(window) - expected).abs() < CLOSE_ENOUGH
}

#[gpui::test]
fn dragging_a_divider_changes_the_shares_and_a_double_click_makes_them_equal(
    cx: &mut TestAppContext,
) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.split_to_the_right();
    let panes = window.place_of("panes");
    let target = point(panes.left() + panes.size.width * 0.3, px(400.0));

    window.drag("divider", target);
    assert!(has_share(&window, 0.3), "{}", first_share(&window));

    window.double_click("divider");
    assert!(has_share(&window, 0.5), "{}", first_share(&window));
}

#[gpui::test]
fn a_divider_moves_with_the_arrow_keys(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.split_to_the_right();
    window.press("cmd-f6");
    window.go_to_with_tab_key("Resize panes");

    window.press("left");

    assert!(has_share(&window, 0.46), "{}", first_share(&window));
    let divider = window.accessible("Splitter", "Resize panes").unwrap();
    assert_eq!(divider.state("numeric_value"), 46.0);
}
