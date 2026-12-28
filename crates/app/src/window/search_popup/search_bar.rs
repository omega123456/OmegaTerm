use gpui::{AnyElement, Div, Entity, ParentElement as _, Styled as _, div};
use gpui_component::input::{Input, InputState};

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::icons::{ControlIcon, control_icon};

const SEARCH_HEIGHT: f32 = 48.0;
const SEARCH_TEXT_SIZE: f32 = 16.0;
const SEARCH_ICON_SIZE: f32 = 16.0;
const SEARCH_LEFT_PADDING: f32 = 16.0;
const SEARCH_RIGHT_PADDING: f32 = 10.0;
const SEARCH_GAP: f32 = 10.0;

pub struct SearchBar<'bar> {
    pub input: &'bar Entity<InputState>,
    pub label: &'static str,
    pub close_button: AnyElement,
}

impl SearchBar<'_> {
    pub fn drawn(self, colours: &WindowColours) -> Div {
        let icon = control_icon(ControlIcon::Search)
            .flex_none()
            .size(sized(SEARCH_ICON_SIZE))
            .text_color(colours.quiet);
        let field = Input::new(self.input)
            .appearance(false)
            .aria_label(self.label)
            .p_0()
            .text_size(sized(SEARCH_TEXT_SIZE))
            .text_color(colours.ink);
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(sized(SEARCH_GAP))
            .h(sized(SEARCH_HEIGHT))
            .pl(sized(SEARCH_LEFT_PADDING))
            .pr(sized(SEARCH_RIGHT_PADDING))
            .child(icon)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .h_full()
                    .child(field),
            )
            .child(self.close_button)
    }
}
