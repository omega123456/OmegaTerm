use gpui::{Bounds, TestAppContext, WindowBounds, point, px, size};
use omegaterm_app::{application, main_window};
use omegaterm_engine::contract::layout::{Layout, WindowPlacement};

use crate::support::sample_application::SampleSetup;

async fn bounds_after_opening_at(
    placement: WindowPlacement,
    cx: &mut TestAppContext,
) -> WindowBounds {
    cx.update(application::prepare);
    let setup = SampleSetup {
        layout: Layout {
            window: Some(placement),
            ..Layout::default()
        },
        ..SampleSetup::default()
    };
    let sample = cx.update(|cx| setup.open(cx));
    let window = cx
        .update(|cx| main_window::open(&sample.application, cx))
        .await
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |_, window, _| window.window_bounds())
        .unwrap()
}

const USUAL_PLACEMENT: WindowPlacement = WindowPlacement {
    left: 40.0,
    top: 60.0,
    width: 900.0,
    height: 600.0,
    is_maximised: false,
};

#[gpui::test]
async fn the_window_opens_where_it_was(cx: &mut TestAppContext) {
    let bounds = bounds_after_opening_at(USUAL_PLACEMENT, cx).await;

    let expected = Bounds::new(point(px(40.0), px(60.0)), size(px(900.0), px(600.0)));
    assert_eq!(bounds, WindowBounds::Windowed(expected));
}

#[gpui::test]
async fn a_window_that_was_on_a_missing_screen_comes_back_into_view(cx: &mut TestAppContext) {
    let far_away = WindowPlacement {
        left: 90_000.0,
        ..USUAL_PLACEMENT
    };

    let bounds = bounds_after_opening_at(far_away, cx).await;

    let display = cx.update(|cx| cx.primary_display().unwrap().bounds());
    assert!(display.contains(&bounds.get_bounds().center()));
}
