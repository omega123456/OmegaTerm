mod model;
mod view;

use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Div, Entity, FocusHandle,
    Focusable as _, InteractiveElement as _, IntoElement, Keystroke, ParentElement as _, Render,
    ScrollHandle, Stateful, StatefulInteractiveElement as _, Styled as _, Subscription, Window,
    div, px,
};
use gpui_component::input::InputState;
use gpui_component::live_region::LiveRegion;
use omegaterm_engine::contract::identifiers::PaneId;

use crate::app_zoom::sized;
use crate::application::open_list::OpenList;
use crate::application::state::Application;
use crate::window::in_window::InWindow;
use crate::window::revealing::RevealFocusedControl;

use model::{AgentList, Movement, StatusFilter};
use view::{
    CloseAction, EmptyState, FilterChip, PaletteFrame, ROWS_PADDING, Row, SEARCH_LABEL, SearchBar,
    empty_state, filter_chips, is_narrow_window, is_short_window, keyboard_guide, search_bar,
};

pub use view::{ACTIVE_CHIP_TINT, SELECTED_TINT};

pub struct AgentOverview {
    application: Entity<Application>,
    list: Option<AgentList>,
    filter: Entity<InputState>,
    focus: FocusHandle,
    close_focus: FocusHandle,
    chip_focuses: [FocusHandle; 4],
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
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder(SEARCH_LABEL));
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
            chip_focuses: std::array::from_fn(|_| cx.focus_handle()),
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
            .is_some_and(|list| !list.items.is_empty())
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

    fn choose_filter(&mut self, filter: StatusFilter, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        let Some(list) = &self.list else {
            return;
        };
        let next = list.with_filter(filter, self.application.read(cx));
        self.reveal_selection |= list.selected_position() != next.selected_position();
        self.list = Some(next);
        window.focus(&self.chip_focuses[filter.position()], cx);
        cx.notify();
    }

    fn step_filter(&mut self, forward: bool, place: InWindow<'_, '_, Self>) {
        let current = self.active_filter();
        let next = match forward {
            true => current.next(),
            false => current.previous(),
        };
        self.choose_filter(next, place);
    }

    fn active_filter(&self) -> StatusFilter {
        self.list
            .as_ref()
            .map_or(StatusFilter::All, |list| list.filter)
    }

    fn open_pane(&self, pane: PaneId, cx: &mut Context<Self>) {
        self.application.update(cx, |application, cx| {
            application.open_overview_pane(pane, cx)
        });
    }

    pub fn press_key(&mut self, keys: &Keystroke, place: InWindow<'_, '_, Self>) -> bool {
        let InWindow { window, cx } = place;
        if keys.key == "tab" && tab_stays_inside(&keys.modifiers) {
            self.move_keyboard_focus(keys.modifiers.shift, InWindow { window, cx });
            return true;
        }
        if keys.modifiers.modified() {
            return false;
        }
        if keys.key == "escape" {
            self.press_escape(InWindow { window, cx });
            return true;
        }
        if self.is_chip_focused(window) {
            return self.press_chip_key(keys.key.as_str(), InWindow { window, cx });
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

    fn press_escape(&mut self, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        let has_query = self.has_agents() && !self.filter.read(cx).value().is_empty();
        if has_query {
            self.filter
                .update(cx, |input, cx| input.set_value("", window, cx));
            let search = self.filter.read(cx).focus_handle(cx);
            window.focus(&search, cx);
            self.refresh(cx);
            return;
        }
        self.application.update(cx, Application::close_list);
    }

    fn press_chip_key(&mut self, key: &str, place: InWindow<'_, '_, Self>) -> bool {
        match key {
            "left" => self.step_filter(false, place),
            "right" => self.step_filter(true, place),
            _ => return false,
        }
        true
    }

    fn is_chip_focused(&self, window: &Window) -> bool {
        self.chip_focuses
            .iter()
            .any(|focus| focus.is_focused(window))
    }

    fn move_keyboard_focus(&self, backwards: bool, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        if !self.has_agents() {
            window.focus(&self.close_focus, cx);
            return;
        }
        let search = self.filter.read(cx).focus_handle(cx);
        let active_chip = self.chip_focuses[self.active_filter().position()].clone();
        let close = self.close_focus.clone();
        let target = match (
            search.is_focused(window),
            self.is_chip_focused(window),
            close.is_focused(window),
            backwards,
        ) {
            (true, _, _, false) => active_chip,
            (true, _, _, true) => close,
            (_, true, _, false) => close,
            (_, true, _, true) => search,
            (_, _, true, false) => search,
            (_, _, true, true) => active_chip,
            _ => search,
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

    fn close_action(&self) -> CloseAction {
        let application = self.application.clone();
        Rc::new(move |cx| application.update(cx, Application::close_list))
    }

    fn rows(&self, list: &AgentList, cx: &Context<Self>) -> Vec<AnyElement> {
        let application = self.application.read(cx);
        list.matches
            .iter()
            .filter_map(|pane| {
                let item = list.item(*pane)?;
                let row = Row {
                    application,
                    item,
                    selected: list.selected_pane() == Some(*pane),
                };
                self.clickable_row(&row, cx)
            })
            .collect()
    }

    fn clickable_row(&self, row: &Row<'_>, cx: &Context<Self>) -> Option<AnyElement> {
        let pane = row.item.pane;
        let open_row =
            cx.listener(move |overview, _: &ClickEvent, _, cx| overview.open_pane(pane, cx));
        Some(row.drawn()?.on_click(open_row).into_any_element())
    }

    fn chips(&self, list: &AgentList, cx: &Context<Self>) -> Vec<Stateful<Div>> {
        let application = self.application.read(cx);
        StatusFilter::ALL
            .into_iter()
            .map(|filter| {
                let chip = FilterChip {
                    filter,
                    count: list.count_for(filter, application),
                    is_active: list.filter == filter,
                    focus: self.chip_focuses[filter.position()].clone(),
                };
                self.clickable_chip(chip, cx)
            })
            .collect()
    }

    fn clickable_chip(&self, chip: FilterChip, cx: &Context<Self>) -> Stateful<Div> {
        let colours = self.application.read(cx).appearance().colours();
        let filter = chip.filter;
        let choose = cx.listener(move |overview, _: &ClickEvent, window, cx| {
            overview.choose_filter(filter, InWindow { window, cx });
        });
        chip.drawn(colours).on_click(choose)
    }

    fn selection_announcement(&self, list: &AgentList, cx: &App) -> Option<LiveRegion> {
        let pane = list.selected_pane()?;
        let item = list.item(pane)?;
        let row = Row {
            application: self.application.read(cx),
            item,
            selected: true,
        };
        Some(
            LiveRegion::new("overview-selection", row.accessible_name()?)
                .absolute()
                .size_0()
                .overflow_hidden(),
        )
    }

    fn content(&self, place: InWindow<'_, '_, Self>) -> Vec<AnyElement> {
        let InWindow { window, cx } = place;
        let colours = *self.application.read(cx).appearance().colours();
        let Some(list) = &self.list else {
            return Vec::new();
        };
        if list.items.is_empty() {
            let state = EmptyState::WithoutAgents {
                close_focus: self.close_focus.clone(),
                close: self.close_action(),
            };
            return vec![empty_state(state, &colours)];
        }
        let header = search_bar(
            SearchBar {
                input: &self.filter,
                close_focus: self.close_focus.clone(),
                close: self.close_action(),
            },
            &colours,
        );
        let chips = filter_chips(self.chips(list, cx), &colours);
        let body = self.rows_area(list, cx);
        let footer =
            (!is_short_window(window)).then(|| keyboard_guide(is_narrow_window(window), &colours));
        [header, chips, body]
            .into_iter()
            .chain(footer)
            .chain(
                self.selection_announcement(list, cx)
                    .map(IntoElement::into_any_element),
            )
            .collect()
    }

    fn rows_area(&self, list: &AgentList, cx: &Context<Self>) -> AnyElement {
        let colours = self.application.read(cx).appearance().colours();
        let query = self.filter.read(cx).value();
        let trimmed = query.trim();
        let rows = match list.matches.is_empty() {
            true => {
                let state = match trimmed.is_empty() {
                    true => EmptyState::FilterMiss,
                    false => EmptyState::SearchMiss(trimmed.to_owned()),
                };
                vec![empty_state(state, colours)]
            }
            false => self.rows(list, cx),
        };
        let area = self.scroll.clone();
        div()
            .id("overview-rows")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .on_action(move |request: &RevealFocusedControl, window, _| {
                request.scroll(&area, window);
            })
            .p(sized(ROWS_PADDING))
            .children(rows)
            .into_any_element()
    }

    fn reveal_selected_row(&mut self) {
        if !std::mem::take(&mut self.reveal_selection) {
            return;
        }
        if let Some(position) = self.list.as_ref().and_then(AgentList::selected_position) {
            self.scroll.scroll_to_item(position);
        }
    }
}

impl Render for AgentOverview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.reveal_selected_row();
        let colours = *self.application.read(cx).appearance().colours();
        let frame = PaletteFrame {
            focus: self.focus.clone(),
            close: self.close_action(),
            colours,
        };
        let parts = self.content(InWindow { window, cx });
        frame.around(parts, window)
    }
}

fn tab_stays_inside(modifiers: &gpui::Modifiers) -> bool {
    let has_command_modifier = modifiers.platform || modifiers.control || modifiers.alt;
    !has_command_modifier && !modifiers.function
}
