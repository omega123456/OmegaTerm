use std::rc::Rc;

use gpui::{
    AnyElement, App, FocusHandle, InteractiveElement as _, IntoElement as _, MouseButton,
    ParentElement as _, Role, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};

use crate::app_zoom::{drawn_length, sized};
use crate::appearance::WindowColours;
use crate::window::floating::deep_floating_shadow;

const OUTER_MARGIN: f32 = 12.0;
const BOTH_SIDES: f32 = 2.0;
const BOTTOM_MARGIN: f32 = 24.0;
const SHORT_TOP_OFFSET: f32 = 14.0;
const SHORT_BOTTOM_MARGIN: f32 = 14.0;
const SHORT_WINDOW_HEIGHT: f32 = 360.0;
const FRAME_CORNER: f32 = 12.0;

pub type CloseAction = Rc<dyn Fn(&mut App)>;

#[derive(Clone, Copy)]
pub struct PopupNames {
    pub list: &'static str,
    pub surroundings: &'static str,
    pub label: &'static str,
}

#[derive(Clone, Copy)]
pub struct PopupPlace {
    pub width: f32,
    pub top_offset: f32,
}

pub struct PopupFrame {
    pub names: PopupNames,
    pub place: PopupPlace,
    pub focus: FocusHandle,
    pub close: CloseAction,
    pub colours: WindowColours,
}

pub fn is_short_window(window: &Window) -> bool {
    window.viewport_size().height < drawn_length(SHORT_WINDOW_HEIGHT, window)
}

impl PopupFrame {
    pub fn around(self, parts: Vec<AnyElement>, window: &Window) -> AnyElement {
        let colours = &self.colours;
        let names = self.names;
        let viewport = window.viewport_size();
        let is_short = is_short_window(window);
        let top_inset = match is_short {
            true => drawn_length(SHORT_TOP_OFFSET, window),
            false => drawn_length(self.place.top_offset, window),
        };
        let bottom_inset = match is_short {
            true => drawn_length(SHORT_BOTTOM_MARGIN, window),
            false => drawn_length(BOTTOM_MARGIN, window),
        };
        let side_margin = drawn_length(OUTER_MARGIN * BOTH_SIDES, window);
        let widest = (viewport.width - side_margin).max(px(0.0));
        let width = drawn_length(self.place.width, window).min(widest);
        let max_height = (viewport.height - top_inset - bottom_inset).max(px(0.0));
        let close_beside = self.close;
        let popup = div()
            .id(names.list)
            .debug_selector(move || names.list.into())
            .role(Role::Dialog)
            .aria_label(names.label)
            .track_focus(&self.focus)
            .w(width)
            .max_h(max_height)
            .flex()
            .flex_col()
            .rounded(sized(FRAME_CORNER))
            .overflow_hidden()
            .border_1()
            .border_color(colours.floating.edge)
            .bg(colours.tab_bar)
            .text_color(colours.ink)
            .shadow(deep_floating_shadow(colours))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .children(parts);
        div()
            .id(names.surroundings)
            .absolute()
            .inset_0()
            .flex()
            .justify_center()
            .items_start()
            .pt(top_inset)
            .pb(bottom_inset)
            .bg(colours.floating.veil)
            .occlude()
            .on_mouse_down(MouseButton::Left, move |_, _, cx| close_beside(cx))
            .child(popup)
            .into_any_element()
    }
}
