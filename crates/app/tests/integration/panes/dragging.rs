use gpui::{Bounds, Pixels, Point, TestAppContext, point, px};
use omegaterm_app::panes::dropping::nearest_edge;
use omegaterm_engine::contract::layout::{SplitDirection, SplitTree};
use omegaterm_engine::workspace::split_tree::Edge;

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

fn near_the_bottom_of(place: Bounds<Pixels>) -> Point<Pixels> {
    point(place.center().x, place.bottom() - px(20.0))
}

#[gpui::test]
fn a_pane_is_dropped_below_another(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let first_pane = window.focused_pane();
    window.split_to_the_right();
    let second_pane = window.focused_pane();
    let target = near_the_bottom_of(window.place_of(&format!("pane-{first_pane}")));

    window.drag_without_letting_go(&format!("pane-header-{second_pane}"), target);
    assert!(window.is_on_screen("drop-area"));
    window.let_go_at(target);

    let SplitTree::Split(split) = window.shown_tab().splits else {
        panic!("the tab has only one pane");
    };
    assert_eq!(split.direction, SplitDirection::Stacked);
    assert_eq!(split.first.pane_ids(), [first_pane]);
    assert!(!window.is_on_screen("drop-area"));
    assert_eq!(window.focused_pane(), second_pane);
}

#[gpui::test]
fn a_pane_dropped_onto_itself_stays(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.split_to_the_right();
    let before = window.shown_tab().splits;
    let pane = window.focused_pane();
    let target = near_the_bottom_of(window.place_of(&format!("pane-{pane}")));

    window.drag(&format!("pane-header-{pane}"), target);

    assert!(window.shown_tab().splits.has_same_layout_as(&before));
}

#[test]
fn the_nearest_edge_follows_the_pointer() {
    let place = Bounds::from_corners(point(px(0.0), px(0.0)), point(px(100.0), px(200.0)));

    assert_eq!(nearest_edge(place, point(px(5.0), px(100.0))), Edge::Left);
    assert_eq!(nearest_edge(place, point(px(95.0), px(100.0))), Edge::Right);
    assert_eq!(nearest_edge(place, point(px(50.0), px(10.0))), Edge::Top);
    assert_eq!(
        nearest_edge(place, point(px(50.0), px(190.0))),
        Edge::Bottom
    );
}
