use gpui::{Div, IntoElement, ParentElement as _, SharedString, Styled as _, div};

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::window::controls::SMALL_TEXT_SIZE;

const SIDE_PADDING: f32 = 14.0;
const TOP_PADDING: f32 = 8.0;
const HINT_GAP: f32 = 6.0;

pub fn footer_area(colours: &WindowColours) -> Div {
    div()
        .flex()
        .flex_none()
        .px(sized(SIDE_PADDING))
        .py(sized(TOP_PADDING))
        .border_t_1()
        .border_color(colours.line)
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colours.quiet)
}

pub fn hint(keys: impl IntoElement, label: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .gap(sized(HINT_GAP))
        .child(keys)
        .child(label.into())
}
