use std::time::Duration;

use gpui::{Point, TestAppContext};
use omegaterm_app::application::state::Application;

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

const TIME_SHOWN: Duration = Duration::from_secs(7);
const ALMOST_THE_TIME_SHOWN: Duration = Duration::from_millis(6_900);

fn window_after_closing_a_tab(cx: &mut TestAppContext) -> WindowTester<'_> {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.change(Application::open_default_tab);
    window.press("cmd-w");
    assert!(window.is_on_screen("reopen"));
    window
}

#[gpui::test]
fn the_offer_to_reopen_leaves_after_seven_seconds(cx: &mut TestAppContext) {
    let mut window = window_after_closing_a_tab(cx);

    window.let_time_pass(ALMOST_THE_TIME_SHOWN);
    assert!(window.is_on_screen("reopen"));

    window.let_time_pass(TIME_SHOWN - ALMOST_THE_TIME_SHOWN);
    assert!(!window.is_on_screen("reopen"));
}

#[gpui::test]
fn the_offer_to_reopen_stays_while_it_is_pointed_at(cx: &mut TestAppContext) {
    let mut window = window_after_closing_a_tab(cx);
    window.let_time_pass(ALMOST_THE_TIME_SHOWN);

    let place = window.place_of("feedback");
    window.move_pointer_to(place.center());
    window.let_time_pass(TIME_SHOWN * 2);
    assert!(window.is_on_screen("reopen"));

    window.move_pointer_to(Point::default());
    window.let_time_pass(ALMOST_THE_TIME_SHOWN);
    assert!(window.is_on_screen("reopen"));
    window.let_time_pass(TIME_SHOWN - ALMOST_THE_TIME_SHOWN);
    assert!(!window.is_on_screen("reopen"));
}

#[gpui::test]
fn the_offer_to_reopen_stays_while_it_has_the_keyboard(cx: &mut TestAppContext) {
    let mut window = window_after_closing_a_tab(cx);
    window.go_to_with_tab_key_from_tab_bar("Reopen");

    window.let_time_pass(TIME_SHOWN * 2);
    assert!(window.has_keyboard_on("Reopen"));

    window.press("tab");
    window.let_time_pass(TIME_SHOWN);
    assert!(!window.is_on_screen("reopen"));
}

#[gpui::test]
fn a_tab_closed_while_the_offer_is_pointed_at_is_offered_as_long(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.change(Application::open_default_tab);
    window.change(Application::open_default_tab);
    window.press("cmd-w");
    let place = window.place_of("feedback");
    window.move_pointer_to(place.center());

    window.press("cmd-w");
    window.let_time_pass(TIME_SHOWN * 2);

    assert!(window.is_on_screen("reopen"));
}

#[gpui::test]
fn the_offer_to_reopen_can_be_accepted_with_mouse_and_keyboard(cx: &mut TestAppContext) {
    let mut window = window_after_closing_a_tab(cx);
    window.click("reopen");
    assert_eq!(window.tab_names().len(), 2);
    assert!(!window.is_on_screen("reopen"));

    window.press("cmd-w");
    window.go_to_with_tab_key_from_tab_bar("Reopen");
    window.press("enter");
    assert_eq!(window.tab_names().len(), 2);
    assert!(!window.is_on_screen("reopen"));

    window.move_pointer_to(Point::default());
    window.press("cmd-w");
    window.let_time_pass(TIME_SHOWN);
    assert!(!window.is_on_screen("reopen"));
}
