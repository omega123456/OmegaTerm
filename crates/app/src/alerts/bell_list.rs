use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FocusHandle, Focusable, IntoElement,
    ParentElement as _, Render, ScrollHandle, Stateful, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, prelude::FluentBuilder as _,
};

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::state::Application;
use crate::background_agents::waiting_list::WaitingList;
use crate::settings_panel::controls::{
    Choice, SegmentedLook, UnderlinedName, segmented, underlined_button,
};
use crate::window::click_look::{ClickLook, ReactsToClicks as _};
use crate::window::floating_list::{
    LIST_WIDTH, ListFrame, ListSide, WIDE_LIST_WIDTH, scrolling_rows,
};

use super::notice_list::NoticeFilter;
use super::notice_row::notice_button;
use super::shown_notice::ShownNotice;

const PADDING: f32 = 12.0;
const SMALL_PADDING: f32 = 8.0;
const UNREAD_LINE_WIDTH: f32 = 3.0;

pub struct BellList {
    application: Entity<Application>,
    filter: NoticeFilter,
    focus: FocusHandle,
    scroll: ScrollHandle,
    waiting: Entity<WaitingList>,
    _application_changed: Subscription,
}

impl Focusable for BellList {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl BellList {
    pub fn new(
        application: &Entity<Application>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            waiting: cx.new(|cx| WaitingList::new(application, window, cx)),
            application: application.clone(),
            filter: NoticeFilter::default(),
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            _application_changed: cx.observe(application, |_, _, cx| cx.notify()),
        }
    }

    fn frame(&self, has_waiting_agents: bool) -> ListFrame {
        let application = self.application.clone();
        ListFrame {
            id: "notice-list",
            name: "Notifications",
            side: ListSide::Left,
            width: match has_waiting_agents {
                true => WIDE_LIST_WIDTH,
                false => LIST_WIDTH,
            },
            focus: self.focus.clone(),
            close: Rc::new(move |cx| application.update(cx, Application::close_list)),
            close_focus: None,
        }
    }

    fn show_only(&mut self, filter: NoticeFilter, cx: &mut Context<Self>) {
        self.filter = filter;
        cx.notify();
    }

    fn mark_all_read(&self, colours: &WindowColours) -> Stateful<Div> {
        let name = UnderlinedName {
            id: "mark-all-read",
            label: "Mark all read",
        };
        let application = self.application.clone();
        underlined_button(name, colours)
            .on_click(move |_, _, cx| application.read(cx).mark_all_notices_read())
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

    fn row(&self, notice: &ShownNotice, colours: &WindowColours) -> AnyElement {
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
        let agents = self.application.read(cx).agent_offers();
        let has_waiting_agents = agents.waiting_count() > 0;
        let waiting = has_waiting_agents.then(|| self.waiting.clone().into_any_element());
        let frame = self.frame(has_waiting_agents);
        let rows = scrolling_rows("notices", &self.scroll).children(self.rows(&colours, cx));
        let notices = [self.filters(&colours, cx), rows.into_any_element()];
        let header = frame.header(self.mark_all_read(&colours), &colours);
        let parts = [header].into_iter().chain(waiting).chain(notices);
        frame.around(parts.collect(), &colours)
    }
}
