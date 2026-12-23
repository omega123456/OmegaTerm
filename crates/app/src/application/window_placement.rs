use std::rc::Rc;

use gpui::{
    App, Bounds, Pixels, PlatformDisplay, Point, Size, Window, WindowBounds, point, px, size,
};
use omegaterm_engine::contract::layout::WindowPlacement;

const FIRST_WINDOW_SIZE: Size<Pixels> = size(px(1200.0), px(760.0));
pub const SMALLEST_WINDOW_SIZE: Size<Pixels> = size(px(420.0), px(280.0));
const GRABBED_POINT_BELOW_TOP: Pixels = px(20.0);
const HALF: f32 = 0.5;

pub struct RestoredWindow {
    pub bounds: WindowBounds,
    pub display: Option<Rc<dyn PlatformDisplay>>,
}

pub fn restored_window(saved: Option<WindowPlacement>, cx: &App) -> RestoredWindow {
    saved
        .and_then(|placement| on_a_display(placement, cx))
        .unwrap_or_else(|| RestoredWindow {
            bounds: WindowBounds::Windowed(Bounds::centered(None, FIRST_WINDOW_SIZE, cx)),
            display: None,
        })
}

fn on_a_display(placement: WindowPlacement, cx: &App) -> Option<RestoredWindow> {
    let bounds = bounds_of(placement);
    let display = cx
        .primary_display()
        .into_iter()
        .chain(cx.displays())
        .find(|display| display.bounds().contains(&point_to_grab(bounds)))?;
    Some(RestoredWindow {
        bounds: with_state(bounds, placement.is_maximised),
        display: Some(display),
    })
}

fn bounds_of(placement: WindowPlacement) -> Bounds<Pixels> {
    let wanted_size = size(
        Pixels::from(placement.width),
        Pixels::from(placement.height),
    );
    Bounds::new(
        point(Pixels::from(placement.left), Pixels::from(placement.top)),
        wanted_size.max(&SMALLEST_WINDOW_SIZE),
    )
}

fn point_to_grab(bounds: Bounds<Pixels>) -> Point<Pixels> {
    point(
        bounds.left() + bounds.size.width * HALF,
        bounds.top() + GRABBED_POINT_BELOW_TOP,
    )
}

const fn with_state(bounds: Bounds<Pixels>, is_maximised: bool) -> WindowBounds {
    if is_maximised {
        return WindowBounds::Maximized(bounds);
    }
    WindowBounds::Windowed(bounds)
}

pub fn placement_of(window: &Window) -> WindowPlacement {
    let state = window.window_bounds();
    let bounds = state.get_bounds();
    WindowPlacement {
        left: f64::from(bounds.left()),
        top: f64::from(bounds.top()),
        width: f64::from(bounds.size.width),
        height: f64::from(bounds.size.height),
        is_maximised: matches!(state, WindowBounds::Maximized(_)),
    }
}
