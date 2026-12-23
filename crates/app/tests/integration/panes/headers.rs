use gpui::{TestAppContext, px, size};
use omegaterm_engine::contract::agents::AgentStatus;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{agent_event, running_event};
use crate::support::window_tester::{Hand, WindowTester};

#[gpui::test]
fn only_tabs_with_several_panes_have_headers(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    let header = format!("pane-header-{pane}");
    assert!(!window.is_on_screen(&header));

    window.split_to_the_right();

    assert!(window.is_on_screen(&header));
}

#[gpui::test]
fn the_buttons_of_a_header_split_and_zoom_their_own_pane(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let first_pane = window.focused_pane();
    window.split_to_the_right();

    window.click(&format!("zoom-{first_pane}"));
    assert_eq!(window.shown_tab().zoomed_pane, Some(first_pane));

    window.click(&format!("zoom-{first_pane}"));
    window.click(&format!("split_down-{first_pane}"));
    assert_eq!(window.shown_tab().splits.pane_ids().len(), 3);
}

#[gpui::test]
fn the_buttons_of_a_narrow_header_move_into_its_menu(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    window.split_to_the_right();
    assert!(window.is_on_screen(&format!("zoom-{pane}")));

    window.cx.simulate_resize(size(px(740.0), px(500.0)));
    window.cx.run_until_parked();

    assert!(!window.is_on_screen(&format!("zoom-{pane}")));
    window.click(&format!("pane-more-{pane}"));
    window.choose_in_menu("Zoom");
    assert_eq!(window.shown_tab().zoomed_pane, Some(pane));
}

#[gpui::test]
fn the_menu_of_a_pane_moves_it_to_its_own_tab(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.split_to_the_right();
    let pane = window.focused_pane();
    window.receive(agent_event(pane, AgentStatus::Idle));

    window.click(&format!("pane-more-{pane}"));
    window.choose_in_menu("Move to its own tab");

    assert_eq!(window.tab_names(), ["Terminal", "Claude Code"]);
    assert_eq!(window.focused_pane(), pane);
}

#[gpui::test]
fn the_buttons_of_a_header_work_while_the_hand_moves(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    window.split_to_the_right();

    window.click_with(Hand::Moving, &format!("zoom-{pane}"));
    assert_eq!(window.shown_tab().zoomed_pane, Some(pane));

    window.click_with(Hand::Moving, &format!("pane-more-{pane}"));
    assert!(window.is_menu_open("Pane"));
}

#[gpui::test]
fn the_buttons_of_a_header_stand_side_by_side_at_every_width(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    window.receive(running_event(pane, "cargo build --release --workspace"));
    window.split_to_the_right();
    let names = ["split_right", "split_down", "zoom", "pane-more"];

    for window_width in [1200.0, 900.0, 740.0] {
        window.cx.simulate_resize(size(px(window_width), px(500.0)));
        window.cx.run_until_parked();
        let shown = names.map(|name| format!("{name}-{pane}"));
        let places: Vec<_> = shown
            .iter()
            .filter(|button| window.is_on_screen(button))
            .cloned()
            .collect::<Vec<_>>()
            .iter()
            .map(|button| window.place_of(button))
            .collect();
        let header = window.place_of(&format!("pane-header-{pane}"));
        assert!(places.is_sorted_by(|left, right| left.right() <= right.left()));
        assert!(places.last().unwrap().right() <= header.right());
    }
}

#[gpui::test]
fn a_split_without_room_is_refused_with_a_note(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.cx.simulate_resize(size(px(420.0), px(280.0)));
    window.cx.run_until_parked();
    window.split_to_the_right();
    window.split_to_the_right();
    window.split_to_the_right();

    let note = "There is no room for another pane";
    assert!(window.accessible("Status", note).is_some());
    assert!(window.shown_tab().splits.pane_ids().len() < 4);
}

#[gpui::test]
fn a_header_says_how_long_a_command_has_been_running(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    window.receive(running_event(pane, "cargo build"));

    let note = window.application.read_with(window.cx, |application, _| {
        omegaterm_app::panes::pane_note::running_text(application.pane(pane).unwrap())
    });

    assert_eq!(note.as_deref(), Some("Running · 1m 47s"));
}
