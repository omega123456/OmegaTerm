use gpui::{Div, Entity, ParentElement as _, Styled as _, div};
use gpui_component::Sizable as _;
use gpui_component::input::{Input, InputState};

use crate::app_zoom::sized;
use crate::appearance::WindowColours;

const HEIGHT: f32 = 28.0;
const SIDE_PADDING: f32 = 8.0;
const TEXT_SIZE: f32 = 13.0;
const CORNER: f32 = 6.0;

pub fn filter_field(
    input: &Entity<InputState>,
    label: &'static str,
    colours: &WindowColours,
) -> Div {
    filter_frame(Input::new(input).aria_label(label), colours)
}

pub fn clearable_filter_field(
    input: &Entity<InputState>,
    label: &'static str,
    colours: &WindowColours,
) -> Div {
    filter_frame(Input::new(input).aria_label(label).cleanable(true), colours)
}

fn filter_frame(input: Input, colours: &WindowColours) -> Div {
    div()
        .mx(sized(SIDE_PADDING))
        .mt(sized(SIDE_PADDING))
        .h(sized(HEIGHT))
        .flex_none()
        .rounded(sized(CORNER))
        .border_1()
        .border_color(colours.line)
        .child(
            input
                .appearance(false)
                .h_full()
                .px(sized(SIDE_PADDING))
                .small()
                .text_size(sized(TEXT_SIZE)),
        )
}
