use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, Focusable, FontWeight, InteractiveElement as _,
    IntoElement, KeyDownEvent, MouseButton, ParentElement as _, Render, Role, ScrollHandle,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _, relative,
};
use omegaterm_engine::contract::notices::Notice;

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::state::Application;
use crate::icons::ControlIcon;
use crate::settings_panel::controls::{
    Choice, SegmentedLook, UnderlinedName, segmented, underlined_button,
};
use crate::window::click_look::{ClickLook, ReactsToClicks as _};
use crate::window::controls::{ToolLook, tool_button};
use crate::window::floating::FloatsOverWindow as _;
use crate::window::revealing::RevealFocusedControl;

use super::notice_list::NoticeFilter;
use super::notice_row::notice_button;

const WIDTH: f32 = 320.0;
const LEFT: f32 = 8.0;
const TOP: f32 = 48.0;
const LARGEST_SHARE_OF_HEIGHT: f32 = 0.8;
const CORNER: f32 = 8.0;
const HEADER_HEIGHT: f32 = 40.0;
const PADDING: f32 = 12.0;
const SMALL_PADDING: f32 = 8.0;
const GAP: f32 = 4.0;
const UNREAD_LINE_WIDTH: f32 = 3.0;

pub struct BellList {
    application: Entity<Application>,
    filter: NoticeFilter,
    focus: FocusHandle,
    scroll: ScrollHandle,
    _application_changed: Subscription,
}

impl Focusable for BellList {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl BellList {
    pub fn new(application: &Entity<Application>, cx: &mut Context<Self>) -> Self {
        Self {
            application: application.clone(),
            filter: NoticeFilter::default(),
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            _application_changed: cx.observe(application, |_, _, cx| cx.notify()),
        }
    }

    fn close(&self, cx: &mut Context<Self>) {
        self.application.update(cx, Application::close_notice_list);
    }

    fn close_on_escape(&self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if event.keystroke.key == "escape" {
            cx.stop_propagation();
            self.close(cx);
        }
    }

    fn show_only(&mut self, filter: NoticeFilter, cx: &mut Context<Self>) {
        self.filter = filter;
        cx.notify();
    }

    fn header(&self, colours: &WindowColours, cx: &Context<Self>) -> AnyElement {
        let close = ToolLook {
            id: "close-notifications".into(),
            icon: ControlIcon::Close,
            label: "Close notifications".into(),
        };
        let mark_all = UnderlinedName {
            id: "mark-all-read",
            label: "Mark all read",
        };
        let application = self.application.clone();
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
                    .child("Notifications"),
            )
            .child(
                underlined_button(mark_all, colours)
                    .on_click(move |_, _, cx| application.read(cx).mark_all_notices_read()),
            )
            .child(
                tool_button(close, colours).on_click(cx.listener(|list, _, _, cx| list.close(cx))),
            )
            .into_any_element()
    }

    fn filters(&self, colours: &WindowColours, cx: &Context<Self>) -> AnyElement {
        let choices = NoticeFilter::ALL.map(|filter| Choice {
            label: filter.label(),
            is_chosen: filter == self.filter,
            value: filter,
        });
        let look = SegmentedLook {
            name: "Notifications shown",
            colours,
        };
        let filters = segmented(&look, choices, |filter| {
            cx.listener(move |list, _, _, cx| list.show_only(filter, cx))
        });
        div()
            .p(sized(SMALL_PADDING))
            .child(filters)
            .into_any_element()
    }

    fn row(&self, notice: &Notice, colours: &WindowColours) -> AnyElement {
        let application = self.application.clone();
        let pane = notice.pane;
        notice_button("notice", notice, colours)
            .px(sized(PADDING))
            .py(sized(SMALL_PADDING))
            .border_l(sized(UNREAD_LINE_WIDTH))
            .when(!notice.is_read, |row| row.border_color(colours.accent))
            .reacts_to_clicks(ClickLook::row(colours))
            .on_click(move |_, _, cx| {
                application.update(cx, |application, cx| application.open_notice(pane, cx));
            })
            .into_any_element()
    }

    fn rows(&self, colours: &WindowColours, cx: &App) -> Vec<AnyElement> {
        let notices = self.application.read(cx).notices();
        let rows: Vec<AnyElement> = notices
            .shown_by(self.filter)
            .map(|notice| self.row(notice, colours))
            .collect();
        if rows.is_empty() {
            return vec![nothing_here(colours)];
        }
        rows
    }
}

fn nothing_here(colours: &WindowColours) -> AnyElement {
    div()
        .p(sized(PADDING))
        .text_color(colours.quiet)
        .child("Nothing here.")
        .into_any_element()
}

impl Render for BellList {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colours = *self.application.read(cx).appearance().colours();
        let scroll = self.scroll.clone();
        let rows = div()
            .id("notices")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .on_action(move |request: &RevealFocusedControl, window, _| {
                request.scroll(&scroll, window);
            })
            .pb(sized(SMALL_PADDING))
            .children(self.rows(&colours, cx));
        let list = div()
            .id("notice-list")
            .debug_selector(|| "notice-list".into())
            .role(Role::Dialog)
            .aria_label("Notifications")
            .track_focus(&self.focus)
            .absolute()
            .left(sized(LEFT))
            .top(sized(TOP))
            .w(sized(WIDTH))
            .max_h(relative(LARGEST_SHARE_OF_HEIGHT))
            .flex()
            .flex_col()
            .rounded(sized(CORNER))
            .floats_over_window(&colours)
            .occlude()
            .on_key_down(cx.listener(|list, event, _, cx| list.close_on_escape(event, cx)))
            .child(self.header(&colours, cx))
            .child(self.filters(&colours, cx))
            .child(rows);
        div()
            .id("around-notice-list")
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|list, _, _, cx| list.close(cx)),
            )
            .child(list.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()))
    }
}
