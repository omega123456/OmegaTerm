use gpui::{Hsla, Modifiers, MouseButton, TestAppContext, point, px};
use omegaterm_engine::contract::snapshot::{PaneSnapshot, ScrollPosition};

use super::pane_tester::{PaneTester, pressed};
use super::snapshots::output;

const LINES_OUT_OF_SIGHT: usize = 200;
const INSIDE_THE_TRACK: gpui::Pixels = px(6.0);
const THUMB_WIDTH: f32 = 6.0;

fn long_output() -> PaneSnapshot {
    let snapshot = output(&["line"; 24]);
    PaneSnapshot {
        scroll: ScrollPosition {
            total_lines: usize::from(snapshot.size.rows) + LINES_OUT_OF_SIGHT,
            lines_below: 0,
        },
        ..snapshot
    }
}

fn thumb_colour(tester: &mut PaneTester) -> Hsla {
    tester.cx.update(|window, _| {
        let width = px(THUMB_WIDTH).scale(window.scale_factor());
        window
            .painted_quads()
            .into_iter()
            .rfind(|quad| quad.bounds.size.width == width)
            .and_then(|quad| quad.background.as_solid())
            .unwrap()
    })
}

#[gpui::test]
fn the_scrollbar_is_clearer_when_it_is_pointed_at_and_when_it_is_held(cx: &mut TestAppContext) {
    let mut tester = PaneTester::open(cx);
    tester.show(long_output());
    let pane = tester.cx.update(|window, _| window.viewport_size());
    let on_the_text = point(px(100.0), px(100.0));
    let on_the_thumb = point(
        pane.width - INSIDE_THE_TRACK,
        pane.height - INSIDE_THE_TRACK,
    );

    tester.move_mouse(on_the_text, Modifiers::none());
    let resting = thumb_colour(&mut tester);
    tester.move_mouse(on_the_thumb, Modifiers::none());
    let pointed_at = thumb_colour(&mut tester);
    tester.press_mouse(pressed(MouseButton::Left, on_the_thumb));
    let held = thumb_colour(&mut tester);

    assert!(resting.a < pointed_at.a);
    assert!(pointed_at.a < held.a);
}
