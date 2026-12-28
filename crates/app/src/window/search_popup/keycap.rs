use gpui::{
    Div, InteractiveElement as _, ParentElement as _, Role, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, div,
};

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::window::click_look::{ClickLook, ReactsToClicks as _};
use crate::window::controls::{FocusOutline as _, SMALL_TEXT_SIZE};

use super::frame::CloseAction;

const SIDE_PADDING: f32 = 6.0;
const BUTTON_SIDE_PADDING: f32 = 8.0;
const BUTTON_TOP_PADDING: f32 = 3.0;
const CORNER: f32 = 5.0;

pub struct KeycapLook<'look> {
    pub height: f32,
    pub colours: &'look WindowColours,
}

pub struct CloseKeycap {
    pub id: &'static str,
    pub label: &'static str,
    pub close: CloseAction,
}

pub fn keycap(keys: impl Into<SharedString>, look: &KeycapLook<'_>) -> Div {
    cap(look.colours)
        .h(sized(look.height))
        .px(sized(SIDE_PADDING))
        .child(keys.into())
}

impl CloseKeycap {
    pub fn drawn(self, colours: &WindowColours) -> Stateful<Div> {
        let Self { id, label, close } = self;
        cap(colours)
            .id(id)
            .debug_selector(move || id.into())
            .role(Role::Button)
            .aria_label(label)
            .focusable()
            .focus_outline(colours)
            .px(sized(BUTTON_SIDE_PADDING))
            .py(sized(BUTTON_TOP_PADDING))
            .reacts_to_clicks(ClickLook::button(colours))
            .on_click(move |_, _, cx| close(cx))
            .child("esc")
    }
}

fn cap(colours: &WindowColours) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(sized(CORNER))
        .border_1()
        .border_color(colours.line)
        .bg(colours.tab_bar.blend(colours.hover))
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colours.quiet)
}
