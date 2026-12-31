use gpui::{
    Bounds, Focusable as _, Modifiers, MouseButton, Pixels, ScrollDelta, ScrollEvent,
    TestAppContext, point, px, size,
};
use omegaterm_engine::contract::requests::{PaneRequest, ScrollMove, SelectionRequest};
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::snapshot::{PaneSnapshot, ScrollPosition};

use crate::support::clickable::{Clickable, assert_all_show_that_they_can_be_clicked};

use super::completion_samples::with_completions;
use super::pane_tester::{ONE_USUAL_NOTCH, PaneTester, pressed};
use super::snapshots::output;

const TOTAL_LINES: usize = 200;
const BUTTON_SELECTOR: &str = "scroll-to-bottom";
const BUTTON_SIDE: Pixels = px(28.0);
const RIGHT_OFFSET: Pixels = px(20.0);
const BOTTOM_OFFSET: Pixels = px(8.0);
const INSIDE_THE_TRACK: Pixels = px(6.0);
const SMALLEST_WIDTH: Pixels = px(96.0);
const SMALLEST_HEIGHT: Pixels = px(120.0);
const DOUBLE_ZOOM: u16 = 200;

fn scrolled_output(lines_below: usize) -> PaneSnapshot {
    PaneSnapshot {
        scroll: ScrollPosition {
            total_lines: TOTAL_LINES,
            lines_below,
        },
        ..output(&["line one", "line two", "line three"])
    }
}

fn button_bounds(tester: &mut PaneTester) -> Option<Bounds<Pixels>> {
    tester.cx.debug_bounds(BUTTON_SELECTOR)
}

fn open_with_reduced_motion(cx: &mut TestAppContext) -> PaneTester {
    let mut tester = PaneTester::open(cx);
    tester.cx.update(|_, cx| cx.set_reduce_motion(true));
    tester
}

fn assert_placed_at_bottom_right(bounds: Bounds<Pixels>, pane_size: gpui::Size<Pixels>, zoom: f32) {
    assert_eq!(bounds.size.width, BUTTON_SIDE * zoom);
    assert_eq!(bounds.size.height, BUTTON_SIDE * zoom);
    assert_eq!(pane_size.width - bounds.right(), RIGHT_OFFSET * zoom);
    assert_eq!(pane_size.height - bounds.bottom(), BOTTOM_OFFSET * zoom);
}

#[gpui::test]
fn the_button_shows_when_scrolled_up_by_one_line_and_hides_at_the_bottom(cx: &mut TestAppContext) {
    let mut tester = open_with_reduced_motion(cx);
    tester.show(scrolled_output(0));
    assert!(button_bounds(&mut tester).is_none());

    tester.show(scrolled_output(1));
    assert!(button_bounds(&mut tester).is_some());

    tester.start_program();
    assert!(button_bounds(&mut tester).is_some());

    tester.show(scrolled_output(0));
    assert!(button_bounds(&mut tester).is_none());
}

#[gpui::test]
fn the_button_hides_in_a_full_screen_program(cx: &mut TestAppContext) {
    let mut tester = open_with_reduced_motion(cx);
    let mut snapshot = scrolled_output(5);
    snapshot.modes.has_alternate_screen = true;

    tester.show(snapshot);

    assert!(button_bounds(&mut tester).is_none());
}

#[gpui::test]
fn the_button_hides_while_the_completion_list_is_open(cx: &mut TestAppContext) {
    let mut tester = open_with_reduced_motion(cx);
    let mut snapshot = with_completions(1, &["checkout", "cherry"]);
    snapshot.scroll = ScrollPosition {
        total_lines: TOTAL_LINES,
        lines_below: 10,
    };

    tester.show(snapshot);

    assert!(button_bounds(&mut tester).is_none());
}

#[gpui::test]
fn the_button_hides_while_dragging_a_selection_or_the_scrollbar(cx: &mut TestAppContext) {
    let mut tester = open_with_reduced_motion(cx);
    tester.show(scrolled_output(20));
    assert!(button_bounds(&mut tester).is_some());

    let start = tester.cell(0, 0);
    let end = tester.cell(0, 5);
    tester.press_mouse(pressed(MouseButton::Left, start));
    tester.move_mouse(end, Modifiers::none());
    assert!(button_bounds(&mut tester).is_none());
    tester.release_mouse(MouseButton::Left, end);
    assert!(button_bounds(&mut tester).is_some());

    let right_edge = tester.cx.update(|window, _| window.viewport_size().width) - INSIDE_THE_TRACK;
    let on_track = point(right_edge, px(250.0));
    tester.move_mouse(on_track, Modifiers::none());
    tester.press_mouse(pressed(MouseButton::Left, on_track));
    assert!(button_bounds(&mut tester).is_none());
    tester.release_mouse(MouseButton::Left, on_track);
    assert!(button_bounds(&mut tester).is_some());
}

#[gpui::test]
fn the_button_hides_in_a_tiny_pane_and_scales_with_app_zoom(cx: &mut TestAppContext) {
    let mut tester = open_with_reduced_motion(cx);
    tester.show(scrolled_output(10));

    let pane_size = tester.cx.update(|window, _| window.viewport_size());
    assert_placed_at_bottom_right(button_bounds(&mut tester).unwrap(), pane_size, 1.0);

    tester
        .cx
        .simulate_resize(size(SMALLEST_WIDTH - px(1.0), SMALLEST_HEIGHT));
    tester.cx.run_until_parked();
    assert!(button_bounds(&mut tester).is_none());

    tester
        .cx
        .simulate_resize(size(SMALLEST_WIDTH, SMALLEST_HEIGHT - px(1.0)));
    tester.cx.run_until_parked();
    assert!(button_bounds(&mut tester).is_none());

    tester
        .cx
        .simulate_resize(size(SMALLEST_WIDTH, SMALLEST_HEIGHT));
    tester.cx.run_until_parked();
    assert!(button_bounds(&mut tester).is_some());

    let mut zoomed = Settings::default();
    zoomed.look.app_zoom = DOUBLE_ZOOM;
    tester.use_settings(&zoomed);
    assert!(button_bounds(&mut tester).is_none());

    let large_size = size(px(400.0), px(300.0));
    tester.cx.simulate_resize(large_size);
    tester.cx.run_until_parked();
    assert_placed_at_bottom_right(button_bounds(&mut tester).unwrap(), large_size, 2.0);
}

#[gpui::test]
fn clicking_the_button_jumps_to_the_bottom_without_clearing_selection_or_closing_find(
    cx: &mut TestAppContext,
) {
    let mut tester = open_with_reduced_motion(cx);
    tester.show(scrolled_output(25));
    let pane = tester.pane.clone();
    tester
        .cx
        .update(|window, cx| pane.update(cx, |pane, cx| pane.find(window, cx)));
    tester.cx.run_until_parked();
    tester.take_requests();

    let center = button_bounds(&mut tester).unwrap().center();
    tester.cx.simulate_click(center, Modifiers::none());
    tester.cx.run_until_parked();

    let requests = tester.take_requests();
    assert_eq!(
        requests,
        [
            PaneRequest::Scroll(ScrollMove::ToBottom),
            PaneRequest::ChangeFocus { is_focused: true },
        ]
    );
    assert!(
        !requests
            .iter()
            .any(|request| matches!(request, PaneRequest::Select(SelectionRequest::Clear)))
    );
    let is_finding = tester
        .pane
        .read_with(&tester.cx, |pane, _| pane.is_finding());
    assert!(is_finding);
    let has_focus = tester
        .cx
        .update(|window, cx| pane.focus_handle(cx).is_focused(window));
    assert!(has_focus);
}

#[gpui::test]
fn turning_the_wheel_over_the_button_still_scrolls_the_pane(cx: &mut TestAppContext) {
    let mut tester = open_with_reduced_motion(cx);
    tester.show(scrolled_output(25));
    tester.take_requests();

    let center = button_bounds(&mut tester).unwrap().center();
    tester.cx.simulate_event(ScrollEvent {
        position: center,
        modifiers: Modifiers::none(),
        delta: ScrollDelta::Lines(point(0.0, ONE_USUAL_NOTCH)),
        ..ScrollEvent::default()
    });
    tester.cx.run_until_parked();

    assert_eq!(
        tester.take_requests(),
        [PaneRequest::Scroll(ScrollMove::LinesUp(3))]
    );
}

#[gpui::test]
fn the_button_shows_that_it_can_be_clicked(cx: &mut TestAppContext) {
    let mut tester = open_with_reduced_motion(cx);
    tester.cx.simulate_accessibility_activation();
    tester.show(scrolled_output(10));

    let clickables = Clickable::all_in_window(&mut tester.cx);

    assert!(
        clickables
            .iter()
            .any(|button| button.selector() == BUTTON_SELECTOR)
    );
    assert_all_show_that_they_can_be_clicked(&clickables, &mut tester.cx);
}

#[gpui::test]
fn the_button_fades_in_unless_motion_is_reduced(cx: &mut TestAppContext) {
    let mut tester = PaneTester::open(cx);
    tester.cx.update(|_, cx| cx.set_reduce_motion(false));
    tester.show(scrolled_output(10));
    let bounds = button_bounds(&mut tester).unwrap();
    let opacity_of = |tester: &mut PaneTester| {
        tester.cx.update(|window, _| {
            let scaled = bounds.scale(window.scale_factor());
            window
                .painted_quads()
                .into_iter()
                .find(|quad| quad.bounds == scaled)
                .and_then(|quad| quad.background.as_solid())
                .map_or(0.0, |colour| colour.a)
        })
    };

    let arriving = opacity_of(&mut tester);
    tester.cx.update(|window, cx| {
        cx.set_reduce_motion(true);
        window.refresh();
    });
    tester.cx.run_until_parked();
    let steady = opacity_of(&mut tester);

    assert!(arriving < steady);
    assert_eq!(steady, 1.0);
}
