use std::time::Duration;

use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, Focusable as _, InteractiveElement as _,
    IntoElement as _, ParentElement as _, Pixels, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Transformation, Window, div, ease_out_quint,
    percentage, px,
};
use omegaterm_engine::contract::requests::{PaneRequest, ScrollMove};

use crate::appearance::WindowColours;
use crate::icons::{ControlIcon, control_icon};
use crate::window::click_look::{ClickLook, ReactsToClicks as _};
use crate::window::controls::FocusOutline as _;
use crate::window::floating::FloatsOverWindow as _;

use super::completion_list;
use super::pane::TerminalPane;
use super::tool_button::readable_tooltip;

const BUTTON_LABEL: &str = "Scroll to bottom";
const BUTTON_SIDE: Pixels = px(28.0);
const CORNER_RADIUS: Pixels = px(6.0);
const ICON_SIDE: Pixels = px(14.0);
const RIGHT_OFFSET: Pixels = px(20.0);
const BOTTOM_OFFSET: Pixels = px(8.0);
const SMALLEST_PANE_WIDTH: Pixels = px(96.0);
const SMALLEST_PANE_HEIGHT: Pixels = px(120.0);
const QUARTER_TURN: f32 = 0.25;
const SOLID: f32 = 1.0;
const TIME_TO_ARRIVE: Duration = Duration::from_millis(220);

#[derive(Default)]
pub struct ScrollToBottomState {
    is_shown: bool,
    appearances: u64,
}

impl ScrollToBottomState {
    pub const fn note_visibility(&mut self, is_shown: bool) {
        if is_shown && !self.is_shown {
            self.appearances += 1;
        }
        self.is_shown = is_shown;
    }

    pub const fn appearance(&self) -> u64 {
        self.appearances
    }
}

impl TerminalPane {
    pub fn scroll_to_bottom(&self) {
        self.send(PaneRequest::Scroll(ScrollMove::ToBottom));
    }

    fn jump_to_bottom_and_focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.scroll_to_bottom();
        self.focus_handle(cx).focus(window, cx);
    }

    pub(super) fn shows_scroll_to_bottom(&self) -> bool {
        if self.snapshot.scroll.lines_below == 0 {
            return false;
        }
        if self.snapshot.modes.has_alternate_screen {
            return false;
        }
        if completion_list::completions(&self.snapshot).is_some() {
            return false;
        }
        if self.pointer.is_dragging() {
            return false;
        }
        self.has_room_for_scroll_to_bottom()
    }

    fn has_room_for_scroll_to_bottom(&self) -> bool {
        let zoom = self.zoom();
        let pane_size = self.drawing.pane_bounds.size;
        pane_size.width >= zoom.enlarge(SMALLEST_PANE_WIDTH)
            && pane_size.height >= zoom.enlarge(SMALLEST_PANE_HEIGHT)
    }

    pub(super) fn scroll_to_bottom_button(&mut self, cx: &Context<Self>) -> Option<AnyElement> {
        let is_shown = self.shows_scroll_to_bottom();
        self.scroll_to_bottom.note_visibility(is_shown);
        if !is_shown {
            return None;
        }
        let zoom = self.zoom();
        let colours = WindowColours::new(&self.look.palette, SOLID);
        let hint = tooltip_text(self.look.scroll_to_bottom_keys.as_deref());
        let icon = control_icon(ControlIcon::Chevron)
            .with_transformation(Transformation::rotate(percentage(QUARTER_TURN)))
            .size(zoom.enlarge(ICON_SIDE))
            .text_color(colours.ink);
        let button = div()
            .id("scroll-to-bottom")
            .debug_selector(|| "scroll-to-bottom".into())
            .focusable()
            .tab_stop(true)
            .role(Role::Button)
            .aria_label(BUTTON_LABEL)
            .occlude()
            .absolute()
            .right(zoom.enlarge(RIGHT_OFFSET))
            .bottom(zoom.enlarge(BOTTOM_OFFSET))
            .flex()
            .items_center()
            .justify_center()
            .size(zoom.enlarge(BUTTON_SIDE))
            .rounded(zoom.enlarge(CORNER_RADIUS))
            .floats_over_window(&colours)
            .reacts_to_clicks(ClickLook::floating_row(&colours))
            .focus_outline(&colours)
            .tooltip(move |window, cx| readable_tooltip(hint.clone()).build(window, cx))
            .on_scroll(cx.listener(|pane, event, _window, cx| pane.turn_wheel(event, cx)))
            .on_click(cx.listener(|pane, _, window, cx| pane.jump_to_bottom_and_focus(window, cx)))
            .child(icon);
        if cx.reduce_motion() {
            return Some(button.into_any_element());
        }
        let arrival = Animation::new(TIME_TO_ARRIVE).with_easing(ease_out_quint());
        let appearance = self.scroll_to_bottom.appearance();
        Some(
            button
                .with_animation(
                    ("scroll-to-bottom-arrives", appearance),
                    arrival,
                    |button, arrived| button.opacity(arrived),
                )
                .into_any_element(),
        )
    }
}

fn tooltip_text(shortcut: Option<&str>) -> SharedString {
    shortcut
        .map_or_else(
            || BUTTON_LABEL.to_owned(),
            |keys| format!("{BUTTON_LABEL} ({keys})"),
        )
        .into()
}
