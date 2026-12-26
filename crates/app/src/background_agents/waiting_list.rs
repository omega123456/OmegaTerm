use std::collections::HashSet;

use gpui::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, Role, ScrollHandle, Stateful,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _,
};
use gpui_component::input::InputState;
use omegaterm_engine::contract::agents::AgentStatus;

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::agent_offers::GroupPlace;
use crate::application::opening_agents::AgentOrder;
use crate::application::state::Application;
use crate::window::click_look::{ClickLook, ReactsToClicks as _};
use crate::window::controls::{
    FocusOutline as _, SMALL_TEXT_SIZE, ToolName, checkbox_in_row, chevron, main_button,
    text_button,
};
use crate::window::filter_field::filter_field;
use crate::window::floating_list::scrolling_rows;
use crate::window::marks::Mark;
use crate::window::revealing::ScrollsIntoView as _;

use super::agent_group::{AgentGroup, GroupKey, counted_agents};
use super::card::names_of;
use super::offers::{AgentIds, MOST_PROJECTS_WITH_PICTURES};
use super::place_picker::{PlaceChosen, PlacePicker};

const PADDING: f32 = 12.0;
const SMALL_PADDING: f32 = 8.0;
const GAP: f32 = 8.0;
const ROW_HEIGHT: f32 = 36.0;
const ROW_PADDING: f32 = 4.0;
const STATUS_MARK_SIZE: f32 = 14.0;
const FILTER_LABEL: &str = "Filter by project or agent";

pub struct WaitingList {
    application: Entity<Application>,
    picker: Entity<PlacePicker>,
    filter: Entity<InputState>,
    selected: HashSet<GroupKey>,
    expanded: Option<GroupKey>,
    scroll: ScrollHandle,
    _subscriptions: [Subscription; 3],
}

struct WaitingRow {
    group: AgentGroup,
    place: GroupPlace,
}

impl WaitingRow {
    fn matches(&self, wanted: &str) -> bool {
        let is_wanted = |text: &str| text.to_lowercase().contains(wanted);
        is_wanted(&self.place.text()) || self.group.names().any(is_wanted)
    }
}

impl WaitingList {
    pub fn new(
        application: &Entity<Application>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let picker = cx.new(|cx| PlacePicker::new(application, window, cx));
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder(FILTER_LABEL));
        let subscriptions = [
            cx.observe(application, |list, _, cx| list.follow(cx)),
            cx.observe(&filter, |_, _, cx| cx.notify()),
            cx.subscribe(&picker, |list, _, chosen, cx| list.open(chosen, cx)),
        ];
        Self {
            application: application.clone(),
            picker,
            filter,
            selected: HashSet::new(),
            expanded: None,
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        }
    }

    fn follow(&mut self, cx: &mut Context<Self>) {
        let groups = self.application.read(cx).agent_offers().waiting_groups();
        let is_waiting = |key: &GroupKey| groups.iter().any(|group| group.key == *key);
        self.selected.retain(is_waiting);
        self.expanded = self.expanded.take().filter(is_waiting);
        self.show_pictures(cx);
        cx.notify();
    }

    fn show_pictures(&self, cx: &mut Context<Self>) {
        let groups = self.application.read(cx).agent_offers().waiting_groups();
        let expanded = groups
            .into_iter()
            .find(|group| Some(&group.key) == self.expanded.as_ref());
        self.picker
            .update(cx, |picker, cx| picker.show(expanded, cx));
    }

    fn open(&self, chosen: &PlaceChosen, cx: &mut Context<Self>) {
        let order = AgentOrder {
            group: chosen.group.clone(),
            place: chosen.place,
            is_always_wanted: false,
        };
        self.application
            .update(cx, |application, cx| application.open_agents(&order, cx));
    }

    fn open_selected(&self, cx: &mut Context<Self>) {
        let groups = self.application.read(cx).agent_offers().waiting_groups();
        let agents: AgentIds = groups
            .iter()
            .filter(|group| self.selected.contains(&group.key))
            .flat_map(AgentGroup::ids)
            .cloned()
            .collect();
        self.application.update(cx, |application, cx| {
            application.open_agents_in_tabs_when_agreed(agents, cx);
        });
    }

    fn switch_row(&mut self, group: &GroupKey, cx: &mut Context<Self>) {
        let is_expanded = self.expanded.as_ref() == Some(group);
        self.expanded = (!is_expanded).then(|| group.clone());
        self.show_pictures(cx);
        cx.notify();
    }

    fn select(&mut self, group: GroupKey, is_selected: bool) {
        match is_selected {
            true => self.selected.insert(group),
            false => self.selected.remove(&group),
        };
    }

    fn select_all(&mut self, cx: &mut Context<Self>) {
        let shown = self.shown_rows(cx);
        let is_everything_selected = self.has_selected_all(&shown);
        for row in shown {
            self.select(row.group.key, !is_everything_selected);
        }
        cx.notify();
    }

    fn has_selected_all(&self, rows: &[WaitingRow]) -> bool {
        rows.iter()
            .all(|row| self.selected.contains(&row.group.key))
    }

    fn all_rows(&self, cx: &App) -> Vec<WaitingRow> {
        let application = self.application.read(cx);
        let groups = application.agent_offers().waiting_groups();
        groups
            .into_iter()
            .map(|group| WaitingRow {
                place: application.place_of_group(&group.key),
                group,
            })
            .collect()
    }

    fn shown_rows(&self, cx: &App) -> Vec<WaitingRow> {
        let rows = self.all_rows(cx);
        if !has_a_filter(&rows) {
            return rows;
        }
        let wanted = self.filter.read(cx).value().trim().to_lowercase();
        rows.into_iter()
            .filter(|row| row.matches(&wanted))
            .collect()
    }

    fn row(&self, row: &WaitingRow, cx: &Context<Self>) -> Div {
        let colours = *self.application.read(cx).appearance().colours();
        let is_expanded = self.expanded.as_ref() == Some(&row.group.key);
        let pictures = is_expanded.then(|| {
            div()
                .px(sized(PADDING))
                .pb(sized(PADDING))
                .child(names_of(&row.group, &colours))
                .child(self.picker.clone())
        });
        div()
            .border_b_1()
            .border_color(colours.line)
            .child(
                div()
                    .flex()
                    .items_center()
                    .pl(sized(PADDING))
                    .child(self.checkbox_of(row, cx))
                    .child(self.button_of(row, cx)),
            )
            .children(pictures)
    }

    fn checkbox_of(&self, row: &WaitingRow, cx: &Context<Self>) -> impl IntoElement + use<> {
        let colours = *self.application.read(cx).appearance().colours();
        let group = row.group.key.clone();
        let name = ToolName {
            id: format!("select-agents-of-{}", group.name()).into(),
            label: format!("Select {}", row.place.text()).into(),
        };
        checkbox_in_row(name, self.selected.contains(&group), &colours).on_click(cx.listener(
            move |list, is_selected: &bool, _, cx| {
                list.select(group.clone(), *is_selected);
                cx.notify();
            },
        ))
    }

    fn button_of(&self, row: &WaitingRow, cx: &Context<Self>) -> Stateful<Div> {
        let colours = *self.application.read(cx).appearance().colours();
        let group = row.group.key.clone();
        let is_expanded = self.expanded.as_ref() == Some(&group);
        let count = counted_agents(row.group.agents.len());
        let needs_the_person = row.group.needs_the_person();
        let state = match needs_the_person {
            true => ", needs you",
            false => "",
        };
        let selector = format!("agents-of-{}", group.name());
        div()
            .id(selector.clone())
            .debug_selector(move || selector)
            .role(Role::Button)
            .aria_label(format!("{}, {count}{state}", row.place.text()))
            .aria_expanded(is_expanded)
            .focusable()
            .tab_stop(true)
            .focus_outline(&colours)
            .scrolls_into_view()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(sized(GAP))
            .min_h(sized(ROW_HEIGHT))
            .py(sized(ROW_PADDING))
            .px(sized(SMALL_PADDING))
            .reacts_to_clicks(ClickLook::row(&colours))
            .child(names_of_place(&row.place, &colours))
            .when(needs_the_person, |button| button.child(needs_you(&colours)))
            .child(
                div()
                    .flex_none()
                    .text_size(sized(SMALL_TEXT_SIZE))
                    .text_color(colours.quiet)
                    .child(count),
            )
            .child(chevron(is_expanded))
            .on_click(cx.listener(move |list, _, _, cx| list.switch_row(&group, cx)))
    }

    fn footer(&self, shown: &[WaitingRow], cx: &Context<Self>) -> Div {
        let colours = *self.application.read(cx).appearance().colours();
        let label = match self.has_selected_all(shown) {
            true => "Select none",
            false => "Select all",
        };
        let open = (!self.selected.is_empty()).then(|| {
            main_button("open-agents-in-tabs", "Open in new tabs", &colours)
                .on_click(cx.listener(|list, _, _, cx| list.open_selected(cx)))
        });
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .p(sized(SMALL_PADDING))
            .child(
                text_button("select-all-agents", label, &colours)
                    .on_click(cx.listener(|list, _, _, cx| list.select_all(cx))),
            )
            .children(open)
    }
}

const fn has_a_filter(rows: &[WaitingRow]) -> bool {
    rows.len() > MOST_PROJECTS_WITH_PICTURES
}

fn names_of_place(place: &GroupPlace, colours: &WindowColours) -> Div {
    let tab = place.starting_tab().map(|tab| {
        div()
            .truncate()
            .text_size(sized(SMALL_TEXT_SIZE))
            .text_color(colours.quiet)
            .child(tab)
    });
    div()
        .flex_1()
        .min_w_0()
        .child(
            div()
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .child(place.project.clone()),
        )
        .children(tab)
}

fn needs_you(colours: &WindowColours) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(sized(GAP / 2.0))
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colours.statuses.needs_you)
        .child(
            Mark::plain(AgentStatus::NeedsYou)
                .drawn(colours)
                .size(sized(STATUS_MARK_SIZE)),
        )
        .child("Needs you")
}

fn nothing_found(colours: &WindowColours) -> AnyElement {
    div()
        .p(sized(PADDING))
        .text_color(colours.quiet)
        .child("No project or agent has this name.")
        .into_any_element()
}

impl Render for WaitingList {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colours = *self.application.read(cx).appearance().colours();
        let has_filter = has_a_filter(&self.all_rows(cx));
        let shown = self.shown_rows(cx);
        let rows: Vec<AnyElement> = shown
            .iter()
            .map(|row| self.row(row, cx).into_any_element())
            .collect();
        let has_rows = !rows.is_empty();
        div()
            .id("agents-waiting-to-open")
            .debug_selector(|| "agents-waiting-to-open".into())
            .role(Role::Group)
            .aria_label("Waiting to open")
            .flex()
            .flex_col()
            .min_h_0()
            .border_b_1()
            .border_color(colours.line)
            .child(
                div()
                    .flex_none()
                    .px(sized(PADDING))
                    .pt(sized(SMALL_PADDING))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Waiting to open"),
            )
            .when(has_filter, |list| {
                list.child(filter_field(&self.filter, FILTER_LABEL, &colours))
            })
            .child(
                scrolling_rows("waiting-agents", &self.scroll)
                    .children(rows)
                    .when(!has_rows, |list| list.child(nothing_found(&colours))),
            )
            .when(has_rows, |list| list.child(self.footer(&shown, cx)))
    }
}
