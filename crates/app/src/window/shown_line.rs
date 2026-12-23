use gpui::{Div, Hsla, Styled as _, div};

use crate::app_zoom::sized;

const WIDTH: f32 = 2.0;
const INSET: f32 = 6.0;

pub fn shown_line(colour: Hsla) -> Div {
    div()
        .absolute()
        .left_0()
        .top(sized(INSET))
        .bottom(sized(INSET))
        .w(sized(WIDTH))
        .rounded_full()
        .bg(colour)
}
