use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, FocusHandle, FontWeight, InteractiveElement as _, IntoElement as _,
    KeyDownEvent, MouseButton, ParentElement as _, Role, ScrollHandle, Stateful,
    StatefulInteractiveElement as _, Styled as _, div, relative,
};

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::icons::ControlIcon;

use super::controls::{ToolLook, tool_button};
use super::floating::FloatsOverWindow as _;
use super::revealing::RevealFocusedControl;

pub const LIST_WIDTH: f32 = 320.0;
pub const WIDE_LIST_WIDTH: f32 = 348.0;
const SIDE: f32 = 8.0;
const TOP: f32 = 48.0;
const LARGEST_SHARE_OF_HEIGHT: f32 = 0.8;
const CORNER: f32 = 8.0;
const HEADER_HEIGHT: f32 = 40.0;
const PADDING: f32 = 12.0;
const SMALL_PADDING: f32 = 8.0;
const GAP: f32 = 4.0;

pub type CloseList = Rc<dyn Fn(&mut App)>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ListSide {
    Left,
    Right,
    Center,
}

#[derive(Clone)]
pub struct ListFrame {
    pub id: &'static str,
    pub name: &'static str,
    pub side: ListSide,
    pub width: f32,
    pub focus: FocusHandle,
    pub close: CloseList,
    pub close_focus: Option<FocusHandle>,
}

impl ListFrame {
    pub fn header(&self, action: Stateful<Div>, colours: &WindowColours) -> AnyElement {
        let name = self.name.to_lowercase();
        let close_look = ToolLook {
            id: format!("close-{name}").into(),
            icon: ControlIcon::Close,
            label: format!("Close {name}").into(),
        };
        let close = Rc::clone(&self.close);
        let button = tool_button(close_look, colours).on_click(move |_, _, cx| close(cx));
        let button = match &self.close_focus {
            Some(focus) => button.track_focus(focus),
            None => button,
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(sized(GAP))
            .h(sized(HEADER_HEIGHT))
            .px(sized(PADDING))
            .border_b_1()
            .border_color(colours.line)
            .child(
                div()
                    .flex_1()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.name),
            )
            .child(action)
            .child(button)
            .into_any_element()
    }

    pub fn around(self, parts: Vec<AnyElement>, colours: &WindowColours) -> AnyElement {
        let close_beside = Rc::clone(&self.close);
        div()
            .id(format!("around-{}", self.id))
            .absolute()
            .inset_0()
            .flex()
            .justify_center()
            .items_center()
            .occlude()
            .on_mouse_down(MouseButton::Left, move |_, _, cx| close_beside(cx))
            .child(self.list(parts, colours))
            .into_any_element()
    }

    fn list(self, parts: Vec<AnyElement>, colours: &WindowColours) -> Stateful<Div> {
        let Self {
            id,
            name,
            close,
            width,
            ..
        } = self;
        let list = div()
            .id(id)
            .debug_selector(move || id.into())
            .role(Role::Dialog)
            .aria_label(name)
            .track_focus(&self.focus)
            .w(sized(width))
            .max_h(relative(LARGEST_SHARE_OF_HEIGHT))
            .flex()
            .flex_col()
            .rounded(sized(CORNER))
            .floats_over_window(colours)
            .occlude()
            .on_key_down(move |event, _, cx| close_on_escape(event, &close, cx))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .children(parts);
        match self.side {
            ListSide::Left => list.absolute().top(sized(TOP)).left(sized(SIDE)),
            ListSide::Right => list.absolute().top(sized(TOP)).right(sized(SIDE)),
            ListSide::Center => list.min_w_0().max_w_full(),
        }
    }
}

fn close_on_escape(event: &KeyDownEvent, close: &CloseList, cx: &mut App) {
    if event.keystroke.key == "escape" {
        cx.stop_propagation();
        close(cx);
    }
}

pub fn scrolling_rows(id: &'static str, scroll: &ScrollHandle) -> Stateful<Div> {
    let area = scroll.clone();
    div()
        .id(id)
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(scroll)
        .on_action(move |request: &RevealFocusedControl, window, _| {
            request.scroll(&area, window);
        })
        .pb(sized(SMALL_PADDING))
}
