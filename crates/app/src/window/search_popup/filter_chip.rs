use gpui::{
    Div, FontWeight, InteractiveElement as _, ParentElement as _, Role, Stateful,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _,
};

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::window::click_look::{ClickLook, ReactsToClicks as _};
use crate::window::controls::SMALL_TEXT_SIZE;

pub const ACTIVE_CHIP_TINT: f32 = 0.08;
const CHIP_GAP: f32 = 2.0;
const ROW_PADDING: f32 = 10.0;
const ROW_BOTTOM: f32 = 8.0;
const TEXT_GAP: f32 = 6.0;
const SIDE_PADDING: f32 = 9.0;
const TOP_PADDING: f32 = 5.0;
const CORNER: f32 = 6.0;

pub struct FilterChip {
    pub id: &'static str,
    pub label: &'static str,
    pub count: usize,
    pub is_active: bool,
    pub is_urgent: bool,
}

pub fn filter_chips(chips: Vec<Stateful<Div>>, colours: &WindowColours) -> Div {
    div()
        .flex()
        .flex_none()
        .flex_wrap()
        .gap(sized(CHIP_GAP))
        .px(sized(ROW_PADDING))
        .pb(sized(ROW_BOTTOM))
        .border_b_1()
        .border_color(colours.line)
        .children(chips)
}

impl FilterChip {
    pub fn drawn(self, colours: &WindowColours) -> Stateful<Div> {
        let id = self.id;
        let count_text = div()
            .when(self.is_urgent, |count| {
                count
                    .text_color(colours.statuses.needs_you)
                    .font_weight(FontWeight::SEMIBOLD)
            })
            .child(self.count.to_string());
        let active_fill = colours.tab_bar.blend(colours.ink.opacity(ACTIVE_CHIP_TINT));
        div()
            .id(id)
            .debug_selector(move || id.into())
            .role(Role::Button)
            .aria_label(format!("{}, {}", self.label, self.count))
            .aria_selected(self.is_active)
            .flex()
            .flex_none()
            .items_center()
            .gap(sized(TEXT_GAP))
            .px(sized(SIDE_PADDING))
            .py(sized(TOP_PADDING))
            .rounded(sized(CORNER))
            .text_size(sized(SMALL_TEXT_SIZE))
            .when(self.is_active, |chip| {
                chip.bg(active_fill)
                    .text_color(colours.ink)
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
            })
            .when(!self.is_active, |chip| {
                chip.text_color(colours.quiet)
                    .reacts_to_clicks(ClickLook::button_without_border(colours))
            })
            .child(self.label)
            .child(count_text)
    }
}
