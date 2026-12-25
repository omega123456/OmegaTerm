use gpui::{Div, Entity, InteractiveElement as _, ParentElement as _, Styled as _, div};
use gpui_component::Sizable as _;
use gpui_component::input::{Input, InputState};

use crate::app_zoom::sized;
use crate::appearance::WindowColours;

const FIELD_HEIGHT: f32 = 28.0;
const FIELD_PADDING: f32 = 6.0;
const TEXT_SIZE: f32 = 13.0;

pub struct NameField<'field> {
    pub field: &'field Entity<InputState>,
    pub selector: &'static str,
    pub label: &'static str,
    pub is_switched_off: bool,
}

impl NameField<'_> {
    pub fn drawn(&self, colours: &WindowColours) -> Div {
        let selector = self.selector;
        div()
            .debug_selector(move || selector.into())
            .h(sized(FIELD_HEIGHT))
            .rounded(sized(FIELD_PADDING))
            .border_1()
            .border_color(colours.accent)
            .bg(colours.terminal)
            .child(
                Input::new(self.field)
                    .aria_label(self.label)
                    .appearance(false)
                    .disabled(self.is_switched_off)
                    .h_full()
                    .px(sized(FIELD_PADDING))
                    .small()
                    .text_size(sized(TEXT_SIZE)),
            )
    }
}
