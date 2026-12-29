use gpui::{
    AnyElement, Context, Div, ElementId, FocusHandle, InteractiveElement as _, IntoElement as _,
    MouseButton, MouseDownEvent, Stateful, StatefulInteractiveElement as _, Styled as _, Window,
    div, prelude::FluentBuilder as _,
};

use crate::app_zoom::sized;
use crate::application::events::MenuKind;
use crate::icons::ControlIcon;
use crate::window::click_look::ClickLook;
use crate::window::controls::{
    KeepsPressFromRow as _, SMALL_TOOL_SIZE, TOOL_SIZE, ToolLook, tool_button,
};

use super::rows::RowId;
use super::{CORNER, TabBar};

const DOTS_EDGE: f32 = 4.0;
const ROOM_FOR_DOTS: f32 = DOTS_EDGE + TOOL_SIZE;
const ROW_GROUP: &str = "row";

pub(super) struct RowLine {
    pub row: RowId,
    pub name: String,
    pub shows_buttons: bool,
    pub has_something_at_the_end: bool,
}

impl RowId {
    fn line_id(self) -> ElementId {
        match self {
            Self::Group(group) => ElementId::NamedInteger("group-head".into(), group.number()),
            Self::Tab(tab) => ElementId::NamedInteger("tab-line".into(), tab.number()),
            Self::Pane(pane) => ElementId::NamedInteger("pane-line".into(), pane.number()),
        }
    }

    fn dots_id(self) -> ElementId {
        match self {
            Self::Group(group) => ElementId::NamedInteger("group-more".into(), group.number()),
            Self::Tab(tab) => ElementId::NamedInteger("tab-more".into(), tab.number()),
            Self::Pane(pane) => ElementId::NamedInteger("pane-row-more".into(), pane.number()),
        }
    }

    const fn menu(self) -> MenuKind {
        match self {
            Self::Group(group) => MenuKind::Group(group),
            Self::Tab(tab) => MenuKind::Tab(tab),
            Self::Pane(pane) => MenuKind::Pane(pane),
        }
    }
}

impl TabBar {
    pub(super) fn row_line(&self, line: &RowLine, cx: &Context<Self>) -> Stateful<Div> {
        let have_dots_the_keyboard = self.row_with_focused_dots == Some(line.row);
        let needs_room_all_the_time = line.has_something_at_the_end || have_dots_the_keyboard;
        let keeps_room = line.shows_buttons && needs_room_all_the_time;
        let room_when_pointed_at = match line.shows_buttons {
            true => sized(ROOM_FOR_DOTS),
            false => sized(0.0),
        };
        let look = ClickLook::row(&self.colours(cx));
        let pointed_at = look.pointed_at.pr(room_when_pointed_at);
        let open_menu = self.opens_menu(line.row.menu());
        div()
            .id(line.row.line_id())
            .group(ROW_GROUP)
            .relative()
            .flex()
            .items_center()
            .rounded(sized(CORNER))
            .when(keeps_room, |line| line.pr(sized(ROOM_FOR_DOTS)))
            .hover(|_| pointed_at)
            .on_mouse_down(MouseButton::Right, move |event: &MouseDownEvent, _, cx| {
                open_menu(event.position, cx);
            })
    }

    pub(super) fn three_dots(&mut self, line: RowLine, cx: &Context<Self>) -> AnyElement {
        let colours = self.colours(cx);
        let open_menu = self.opens_menu(line.row.menu());
        let focus = self.focus_of_dots(line.row, cx);
        let look = ToolLook {
            id: line.row.dots_id(),
            icon: ControlIcon::More,
            label: format!("More for {}", line.name).into(),
        };
        let is_group = matches!(line.row, RowId::Group(_));
        tool_button(look, &colours)
            .when(is_group, |button| button.size(sized(SMALL_TOOL_SIZE)))
            .track_focus(&focus)
            .absolute()
            .right(sized(DOTS_EDGE))
            .bg(colours.raised)
            .opacity(0.0)
            .group_hover(ROW_GROUP, |style| style.opacity(1.0))
            .focus(|style| style.opacity(1.0))
            .keeps_press_from_row()
            .on_click(move |event, _, cx| open_menu(event.position(), cx))
            .into_any_element()
    }

    fn focus_of_dots(&mut self, row: RowId, cx: &Context<Self>) -> FocusHandle {
        self.dots_focus
            .entry(row)
            .or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone()
    }

    pub(super) fn note_focused_dots(&mut self, window: &Window) {
        let focused = self
            .dots_focus
            .iter()
            .find(|(_, handle)| handle.is_focused(window));
        self.row_with_focused_dots = focused.map(|(row, _)| *row);
    }
}
