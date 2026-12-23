use gpui::{Pixels, Point, Window, point, px};

use crate::app_zoom::AppZoom;

use super::title_bar::TITLE_BAR_HEIGHT;

const LEFT: Pixels = px(12.0);
const HEIGHT: Pixels = px(14.0);
const HALF: f32 = 0.5;

pub fn place_of_system_buttons(zoom: AppZoom) -> Point<Pixels> {
    let title_bar = zoom.enlarge(px(TITLE_BAR_HEIGHT));
    point(LEFT, (title_bar - HEIGHT) * HALF)
}

#[cfg(target_os = "macos")]
pub fn centre_system_buttons(zoom: AppZoom, window: &Window) {
    window.set_traffic_light_position(place_of_system_buttons(zoom));
}

#[cfg(not(target_os = "macos"))]
pub const fn centre_system_buttons(_zoom: AppZoom, _window: &Window) {}
