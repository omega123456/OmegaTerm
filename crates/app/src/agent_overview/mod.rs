mod model;
mod view;

use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement, Keystroke, ParentElement as _, Render, Role,
    ScrollHandle, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _, px,
};
use gpui_component::input::InputState;
use gpui_component::live_region::LiveRegion;
use omegaterm_engine::contract::identifiers::PaneId;

use crate::app_zoom::sized;
use crate::application::open_list::OpenList;
use crate::application::state::Application;
use crate::window::controls::{SMALL_TEXT_SIZE, focus_outline};
use crate::window::filter_field::clearable_filter_field;
use crate::window::floating_list::{ListFrame, ListSide, WIDE_LIST_WIDTH, scrolling_rows};
use crate::window::in_window::InWindow;

use model::{AgentList, Movement};
use view::{Row, empty, keyboard_guide, project_heading};

const FILTER_LABEL: &str = "Filter by project or agent";

pub struct AgentOverview {
    application: Entity<Application>,
    list: Option<AgentList>,
    filter: Entity<InputState>,
    focus: FocusHandle,
    close_focus: FocusHandle,
    scroll: ScrollHandle,
    reveal_selection: bool,
    _subscriptions: [Subscription; 2],
}

impl AgentOverview {
    pub fn new(
        application: &Entity<Application>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder(FILTER_LABEL));
        let subscriptions = [
            cx.observe_in(application, window, |overview, _, window, cx| {
                overview.follow(InWindow { window, cx });
            }),
            cx.observe(&filter, |overview, _, cx| overview.refresh(cx)),
        ];
        Self {
            application: application.clone(),
            list: None,
            filter,
            focus: cx.focus_handle(),
            close_focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            reveal_selection: false,
            _subscriptions: subscriptions,
        }
    }

    pub fn take_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.list.is_none() {
            self.filter
                .update(cx, |input, cx| input.set_value("", window, cx));
            self.scroll.set_offset(gpui::point(px(0.0), px(0.0)));
            self.list = Some(AgentList::default());
        }
        self.refresh(cx);
        let target = match self.has_agents() {
            true => self.filter.read(cx).focus_handle(cx),
            false => self.focus.clone(),
        };
        window.focus(&target, cx);
    }

    fn has_agents(&self) -> bool {
        self.list
            .as_ref()
            .is_some_and(|list| !list.projects.is_empty())
    }

    fn follow(&mut self, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        if self.application.read(cx).open_list() != Some(OpenList::Agents) {
            self.list = None;
            return;
        }
        let had_agents = self.has_agents();
        self.refresh(cx);
        let lost_filter = had_agents && !self.has_agents();
        if lost_filter && self.focus.contains_focused(window, cx) {
            window.focus(&self.focus, cx);
        }
        let gained_filter = !had_agents && self.has_agents();
        if gained_filter && self.focus.is_focused(window) {
            let filter = self.filter.read(cx).focus_handle(cx);
            window.focus(&filter, cx);
        }
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let Some(list) = &self.list else {
            return;
        };
        let input = self.filter.read(cx).value();
        let next = list.updated(self.application.read(cx), &input);
        self.reveal_selection |= list.selected_position() != next.selected_position();
        self.list = Some(next);
        cx.notify();
    }

    fn open_pane(&self, pane: PaneId, cx: &mut Context<Self>) {
        self.application.update(cx, |application, cx| {
            application.open_overview_pane(pane, cx)
        });
    }

    pub fn press_key(&mut self, keys: &Keystroke, place: InWindow<'_, '_, Self>) -> bool {
        let InWindow { window, cx } = place;
        if keys.key == "tab" && tab_stays_inside(&keys.modifiers) {
            self.move_keyboard_focus(InWindow { window, cx });
            return true;
        }
        if keys.modifiers.modified() {
            return false;
        }
        if keys.key == "escape" {
            self.application.update(cx, Application::close_list);
            return true;
        }
        let is_filter_focused = self.filter.read(cx).focus_handle(cx).is_focused(window);
        let has_list_focus = self.focus.is_focused(window);
        if !is_filter_focused && !has_list_focus {
            return false;
        }
        match keys.key.as_str() {
            "up" => self.move_selection(Movement::Up, cx),
            "down" => self.move_selection(Movement::Down, cx),
            "home" => self.move_selection(Movement::First, cx),
            "end" => self.move_selection(Movement::Last, cx),
            "enter" => self.open_selected(cx),
            _ => return false,
        }
        true
    }

    fn move_keyboard_focus(&self, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        let use_filter = self.has_agents() && self.close_focus.is_focused(window);
        let target = match use_filter {
            true => self.filter.read(cx).focus_handle(cx),
            false => self.close_focus.clone(),
        };
        window.focus(&target, cx);
    }

    fn move_selection(&mut self, movement: Movement, cx: &mut Context<Self>) {
        if let Some(list) = &mut self.list {
            list.selected = list.moved_to(movement);
            self.reveal_selection = true;
            cx.notify();
        }
    }

    fn open_selected(&self, cx: &mut Context<Self>) {
        let selected = self.list.as_ref().and_then(AgentList::selected_pane);
        if let Some(pane) = selected {
            self.open_pane(pane, cx);
        }
    }

    fn frame(&self) -> ListFrame {
        let application = self.application.clone();
        ListFrame {
            id: "agents-overview-list",
            name: "Agents",
            side: ListSide::Center,
            width: WIDE_LIST_WIDTH,
            focus: self.focus.clone(),
            close: Rc::new(move |cx| application.update(cx, Application::close_list)),
            close_focus: Some(self.close_focus.clone()),
        }
    }

    fn rows(&self, list: &AgentList, cx: &Context<Self>) -> Vec<AnyElement> {
        list.projects
            .iter()
            .flat_map(|project| self.project_rows(project, cx))
            .collect()
    }

    fn project_rows(&self, project: &model::Project, cx: &Context<Self>) -> Vec<AnyElement> {
        let Some(list) = &self.list else {
            return Vec::new();
        };
        let mut rows = list
            .visible_panes(project)
            .filter_map(|pane| {
                let row = Row {
                    application: self.application.read(cx),
                    pane,
                    project: &project.label,
                    selected: list.selected_pane() == Some(pane),
                };
                self.clickable_row(&row, cx)
            })
            .peekable();
        let heading = rows
            .peek()
            .map(|_| project_heading(&project.label, project.panes[0]));
        heading.into_iter().chain(rows).collect()
    }

    fn clickable_row(&self, row: &Row<'_>, cx: &Context<Self>) -> Option<AnyElement> {
        let pane = row.pane;
        let open_row =
            cx.listener(move |overview, _: &ClickEvent, _, cx| overview.open_pane(pane, cx));
        Some(row.drawn()?.on_click(open_row).into_any_element())
    }

    fn selection_announcement(&self, list: &AgentList, cx: &App) -> Option<LiveRegion> {
        let pane = list.selected_pane()?;
        let project = list
            .projects
            .iter()
            .find(|project| project.panes.contains(&pane))?;
        let row = Row {
            application: self.application.read(cx),
            pane,
            project: &project.label,
            selected: true,
        };
        Some(
            LiveRegion::new("overview-selection", row.accessible_name()?)
                .absolute()
                .size_0()
                .overflow_hidden(),
        )
    }

    fn content(&self, frame: &ListFrame, place: InWindow<'_, '_, Self>) -> Vec<AnyElement> {
        let InWindow { window, cx } = place;
        let application = self.application.read(cx);
        let colours = application.appearance().colours();
        let Some(list) = &self.list else {
            return Vec::new();
        };
        let query = self.filter.read(cx).value();
        let total = list
            .projects
            .iter()
            .map(|project| project.panes.len())
            .sum::<usize>();
        let found = list.matches.len();
        let count = match query.trim().is_empty() {
            true => format!("{total} open"),
            false => format!("{found} of {total}"),
        };
        let count = div()
            .id("overview-result-count")
            .role(Role::Status)
            .aria_label(count.clone())
            .text_size(sized(SMALL_TEXT_SIZE))
            .text_color(colours.quiet)
            .child(count);
        let filter = (total > 0).then(|| {
            let focused = self.filter.read(cx).focus_handle(cx).is_focused(window);
            clearable_filter_field(&self.filter, FILTER_LABEL, colours)
                .when(focused, |field| field.shadow(focus_outline(colours)))
                .into_any_element()
        });
        let rows = match found {
            0 => vec![empty(&query, total > 0, colours)],
            _ => self.rows(list, cx),
        };
        let rows = scrolling_rows("overview-rows", &self.scroll)
            .children(rows)
            .into_any_element();
        [frame.header(count, colours)]
            .into_iter()
            .chain(filter)
            .chain([rows, keyboard_guide(found > 0, colours)])
            .chain(
                self.selection_announcement(list, cx)
                    .map(IntoElement::into_any_element),
            )
            .collect()
    }
}

impl Render for AgentOverview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.reveal_selected_row();
        let colours = *self.application.read(cx).appearance().colours();
        let frame = self.frame();
        let parts = self.content(&frame, InWindow { window, cx });
        frame.around(parts, &colours)
    }
}

fn tab_stays_inside(modifiers: &gpui::Modifiers) -> bool {
    let has_command_modifier = modifiers.platform || modifiers.control || modifiers.alt;
    !has_command_modifier && !modifiers.function
}

impl AgentOverview {
    fn reveal_selected_row(&mut self) {
        if !std::mem::take(&mut self.reveal_selection) {
            return;
        }
        if let Some(position) = self.list.as_ref().and_then(AgentList::selected_position) {
            self.scroll.scroll_to_item(position);
        }
    }
}
