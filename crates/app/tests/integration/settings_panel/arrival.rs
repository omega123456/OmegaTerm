use std::time::Duration;

use gpui::{Pixels, TestAppContext, px, size};
use omegaterm_engine::contract::requests::{PaneRequest, Request};

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

const PANEL_WIDTH: Pixels = px(320.0);
const ONE_FRAME: Duration = Duration::from_millis(16);
const FRAMES_UNTIL_AFTER_THE_ARRIVAL: usize = 14;

struct PanelEdges {
    panes: Pixels,
    settings: Pixels,
}

fn window_with_motion(cx: &mut TestAppContext) -> WindowTester<'_> {
    let window = WindowTester::open(SampleSetup::default(), cx);
    window.cx.update(|_, cx| cx.set_reduce_motion(false));
    window
}

fn draw_next_frame(window: &mut WindowTester<'_>) {
    window.let_time_pass(ONE_FRAME);
    window.cx.update(|window, _| window.refresh());
    window.cx.run_until_parked();
}

fn edges(window: &mut WindowTester<'_>) -> PanelEdges {
    PanelEdges {
        panes: window.place_of("panes").right(),
        settings: window.place_of("settings-panel").left(),
    }
}

fn count_resizes(window: &WindowTester<'_>) -> usize {
    let requests = window.requests.all();
    let resizes = requests.iter().filter(|request| {
        matches!(
            request,
            Request::Pane {
                request: PaneRequest::Resize(_),
                ..
            }
        )
    });
    resizes.count()
}

#[gpui::test]
fn the_panes_stay_visible_right_up_to_the_arriving_panel(cx: &mut TestAppContext) {
    let mut window = window_with_motion(cx);
    let window_edge = window.place_of("panes").right();

    window.press("cmd-,");
    let mut places = vec![edges(&mut window)];
    for _ in 0..FRAMES_UNTIL_AFTER_THE_ARRIVAL {
        draw_next_frame(&mut window);
        places.push(edges(&mut window));
    }

    for place in &places {
        assert_eq!(place.panes, place.settings);
    }
    assert!(places.is_sorted_by(|earlier, later| earlier.settings >= later.settings));
    assert!(places[1].settings < window_edge);
    assert!(places[1].settings > window_edge - PANEL_WIDTH);
    assert_eq!(places.last().unwrap().settings, window_edge - PANEL_WIDTH);
}

#[gpui::test]
fn the_shell_is_resized_once_when_the_panel_has_arrived(cx: &mut TestAppContext) {
    let mut window = window_with_motion(cx);
    let resizes_before = count_resizes(&window);

    window.press("cmd-,");
    draw_next_frame(&mut window);
    draw_next_frame(&mut window);
    assert_eq!(count_resizes(&window), resizes_before);

    for _ in 0..FRAMES_UNTIL_AFTER_THE_ARRIVAL {
        draw_next_frame(&mut window);
    }
    assert_eq!(count_resizes(&window), resizes_before + 1);
}

#[gpui::test]
fn the_panes_take_the_place_of_a_closed_panel_at_once(cx: &mut TestAppContext) {
    let mut window = window_with_motion(cx);
    let window_edge = window.place_of("panes").right();
    window.press("cmd-,");
    draw_next_frame(&mut window);

    window.press("cmd-,");

    assert!(!window.is_on_screen("settings-panel"));
    assert_eq!(window.place_of("panes").right(), window_edge);
}

#[gpui::test]
fn in_a_narrow_window_the_panel_rises_from_below_over_whole_panes(cx: &mut TestAppContext) {
    let mut window = window_with_motion(cx);
    window.cx.simulate_resize(size(px(600.0), px(900.0)));
    window.cx.run_until_parked();
    let panes = window.place_of("panes");

    window.press("cmd-,");
    assert_eq!(window.place_of("settings-panel").top(), panes.bottom());

    draw_next_frame(&mut window);
    assert_eq!(window.place_of("panes"), panes);
    let on_the_way = window.place_of("settings-panel").top();
    assert!(on_the_way < panes.bottom());

    for _ in 0..FRAMES_UNTIL_AFTER_THE_ARRIVAL {
        draw_next_frame(&mut window);
    }
    let panel = window.place_of("settings-panel");
    assert!(panel.top() < on_the_way);
    assert_eq!(panel.bottom(), panes.bottom());
    assert_eq!(window.place_of("panes"), panes);
}

#[gpui::test]
fn with_reduced_motion_the_panel_is_in_place_at_once(cx: &mut TestAppContext) {
    let mut window = window_with_motion(cx);
    window.cx.update(|_, cx| cx.set_reduce_motion(true));
    let window_edge = window.place_of("panes").right();

    window.press("cmd-,");

    let place = edges(&mut window);
    assert_eq!(place.settings, window_edge - PANEL_WIDTH);
    assert_eq!(place.panes, place.settings);
}
