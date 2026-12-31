use std::time::Duration;

use futures::{FutureExt as _, StreamExt as _};
use gpui::{Modifiers, MouseButton, TestAppContext, point, px, size};
use omegaterm_app::app_zoom::AppZoom;
use omegaterm_app::terminal_pane::scrollbar::Scrollbar;
use omegaterm_engine::contract::requests::{PaneRequest, ScrollMove};
use omegaterm_engine::contract::settings::LookSettings;
use omegaterm_engine::contract::snapshot::{PaneSnapshot, ScrollPosition};

use super::pane_tester::{ONE_USUAL_NOTCH, PaneTester, pressed};
use super::snapshots::output;

const TOTAL_LINES: usize = 1024;
const LINES_OUT_OF_SIGHT: usize = 1000;
const BEFORE_SCROLLBAR_HIDES: Duration = Duration::from_millis(800);
const LONGER_THAN_THE_SCROLLBAR_SHOWS: Duration = Duration::from_secs(2);

fn long_output(lines_below: usize) -> PaneSnapshot {
    PaneSnapshot {
        scroll: ScrollPosition {
            total_lines: TOTAL_LINES,
            lines_below,
        },
        ..output(&["some output"])
    }
}

fn tester_with_long_output(cx: &mut TestAppContext) -> PaneTester {
    let mut tester = PaneTester::open(cx);
    tester.show(long_output(0));
    tester.take_requests();
    tester
}

#[gpui::test]
fn a_trackpad_scrolls_as_far_as_the_fingers_and_keeps_small_moves(cx: &mut TestAppContext) {
    let mut tester = tester_with_long_output(cx);

    tester.swipe_by_lines(3.0, Modifiers::none());
    tester.swipe_by_lines(-0.75, Modifiers::none());
    tester.swipe_by_lines(-0.75, Modifiers::none());

    assert_eq!(
        tester.take_requests(),
        [
            PaneRequest::Scroll(ScrollMove::LinesUp(3)),
            PaneRequest::Scroll(ScrollMove::LinesDown(1)),
        ]
    );
}

#[gpui::test]
fn one_row_of_reverse_movement_leaves_either_edge(cx: &mut TestAppContext) {
    let mut tester = tester_with_long_output(cx);

    tester.swipe_by_lines(-0.75, Modifiers::none());
    tester.swipe_by_lines(1.0, Modifiers::none());
    assert_eq!(
        tester.take_requests(),
        [PaneRequest::Scroll(ScrollMove::LinesUp(1))]
    );

    tester.show(long_output(LINES_OUT_OF_SIGHT));
    tester.swipe_by_lines(0.75, Modifiers::none());
    tester.swipe_by_lines(-0.5, Modifiers::none());
    tester.swipe_by_lines(-0.5, Modifiers::none());
    assert_eq!(
        tester.take_requests(),
        [PaneRequest::Scroll(ScrollMove::LinesDown(1))]
    );
}

#[gpui::test]
fn a_partial_reverse_in_the_middle_offsets_the_previous_movement(cx: &mut TestAppContext) {
    let mut tester = tester_with_long_output(cx);
    tester.show(long_output(LINES_OUT_OF_SIGHT / 2));

    tester.swipe_by_lines(0.75, Modifiers::none());
    tester.swipe_by_lines(-1.0, Modifiers::none());
    assert!(tester.take_requests().is_empty());
    tester.swipe_by_lines(-0.75, Modifiers::none());
    assert_eq!(
        tester.take_requests(),
        [PaneRequest::Scroll(ScrollMove::LinesDown(1))]
    );
}

#[gpui::test]
fn a_wheel_notch_scrolls_three_lines(cx: &mut TestAppContext) {
    let mut tester = tester_with_long_output(cx);

    tester.turn_wheel(ONE_USUAL_NOTCH, Modifiers::none());
    tester.turn_wheel(-ONE_USUAL_NOTCH, Modifiers::none());

    assert_eq!(
        tester.take_requests(),
        [
            PaneRequest::Scroll(ScrollMove::LinesUp(3)),
            PaneRequest::Scroll(ScrollMove::LinesDown(3)),
        ]
    );
}

#[gpui::test]
fn the_scrollbar_can_be_dragged_while_the_pointer_is_over_the_pane(cx: &mut TestAppContext) {
    let mut tester = tester_with_long_output(cx);
    let right_edge = tester.cx.update(|window, _cx| window.viewport_size().width) - px(6.0);
    tester.move_mouse(point(right_edge, px(100.0)), Modifiers::none());

    tester.press_mouse(pressed(MouseButton::Left, point(right_edge, px(495.0))));
    tester.take_requests();
    tester.move_mouse(point(right_edge, px(0.0)), Modifiers::none());
    tester.release_mouse(MouseButton::Left, point(right_edge, px(0.0)));

    let to_the_top = ScrollMove::ToLinesBelow(LINES_OUT_OF_SIGHT);
    assert_eq!(tester.take_requests(), [PaneRequest::Scroll(to_the_top)]);
}

#[gpui::test]
fn extending_scrollbar_visibility_does_not_redraw_the_same_screen(cx: &mut TestAppContext) {
    let mut tester = tester_with_long_output(cx);
    let mut notifications = cx.notifications(&tester.pane);

    tester.turn_wheel(-ONE_USUAL_NOTCH, Modifiers::none());
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    tester.turn_wheel(-ONE_USUAL_NOTCH, Modifiers::none());
    assert_eq!(notifications.next().now_or_never(), None);
}

#[gpui::test]
fn a_hidden_scrollbar_does_not_take_clicks(cx: &mut TestAppContext) {
    let mut tester = tester_with_long_output(cx);
    let right_edge = tester.cx.update(|window, _cx| window.viewport_size().width) - px(6.0);
    let at_scrollbar = point(right_edge, px(250.0));
    let scrolls = |tester: &PaneTester| {
        let requests = tester.take_requests();
        requests
            .iter()
            .any(|request| matches!(request, PaneRequest::Scroll(_)))
    };

    for _ in 0..2 {
        tester.turn_wheel(ONE_USUAL_NOTCH, Modifiers::none());
        tester.cx.executor().advance_clock(BEFORE_SCROLLBAR_HIDES);
    }
    tester.take_requests();
    tester.press_mouse(pressed(MouseButton::Left, at_scrollbar));
    tester.release_mouse(MouseButton::Left, at_scrollbar);
    assert!(scrolls(&tester));

    tester
        .cx
        .executor()
        .advance_clock(LONGER_THAN_THE_SCROLLBAR_SHOWS);
    tester.press_mouse(pressed(MouseButton::Left, at_scrollbar));
    assert!(!scrolls(&tester));
}

#[test]
fn the_scrollbar_shows_where_the_visible_lines_are() {
    let pane = gpui::Bounds::new(point(px(0.0), px(0.0)), size(px(400.0), px(300.0)));
    let zoom = AppZoom::of(&LookSettings::default());
    let thumb = |lines_below| {
        Scrollbar::new(pane, &long_output(lines_below), zoom)
            .unwrap()
            .thumb()
    };

    assert_eq!(thumb(0).bottom(), pane.bottom());
    assert_eq!(thumb(LINES_OUT_OF_SIGHT).top(), pane.top());
    let middle = thumb(LINES_OUT_OF_SIGHT / 2);
    assert!((middle.center().y - pane.center().y).abs() < px(1.0));
    assert!(Scrollbar::new(pane, &output(&["short"]), zoom).is_none());
}
