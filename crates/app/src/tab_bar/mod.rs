pub mod dragging;
mod group_view;
mod renaming;
mod row_line;
pub(crate) mod row_text;
mod row_view;
pub mod rows;
mod tools;

use std::collections::HashMap;

use gpui::{
    AnyElement, AppContext as _, Context, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _, Pixels,
    Point, Render, Role, ScrollHandle, StatefulInteractiveElement as _, Styled as _, Subscription,
    Window, div, prelude::FluentBuilder as _, px,
};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::scroll::ScrollableElement as _;
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::layout::TabBarLayout;
use omegaterm_engine::workspace::state::Workspace;

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::events::{ApplicationEvent, MenuKind, WantedMenu};
use crate::application::state::Application;
use crate::settings_panel::controls::{UnderlinedName, underlined_button};
use crate::window::click_look::{ClickLook, ReactsToClicks as _};
use crate::window::controls::FocusOutline as _;
use crate::window::in_window::InWindow;
use crate::window::marks::Mark;
use crate::window::notice_strip::notice_strip;

use dragging::{DraggedTab, DraggedTabBarEdge, NothingToShow, marked_as_drop_place};
use renaming::Renaming;
use rows::{RowId, TabBarRows};

const ICON_ONLY_WIDTH: Pixels = px(52.0);
const EDGE_GRAB_WIDTH: f32 = 8.0;
const EDGE_KEY_STEP: f64 = 16.0;
const LIST_PADDING: f32 = 8.0;
const NARROW_LIST_PADDING: f32 = 4.0;
const LIST_BOTTOM_PADDING: f32 = 12.0;
const EMPTY_TEXT_PADDING: f32 = 12.0;
const WAITING_BAR_GAP: f32 = 8.0;
const WAITING_BAR_PADDING: f32 = 6.0;
const CORNER: f32 = 6.0;
const MARK_SIZE: f32 = 14.0;
const DOUBLE_CLICK: usize = 2;

pub struct TabBar {
    application: Entity<Application>,
    filter: Entity<InputState>,
    is_filter_focused: bool,
    renaming: Option<Renaming>,
    row_focus: HashMap<RowId, FocusHandle>,
    dots_focus: HashMap<RowId, FocusHandle>,
    row_with_focused_dots: Option<RowId>,
    shown_rows: Vec<RowId>,
    scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl TabBar {
    pub fn new(
        application: Entity<Application>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder("Filter tabs"));
        let subscriptions = vec![
            cx.observe(&application, |_, _, cx| cx.notify()),
            cx.subscribe_in(&application, window, |tab_bar, _, event, window, cx| {
                tab_bar.receive(event, InWindow { window, cx });
            }),
            cx.subscribe(&filter, |_, _, event, cx| match event {
                InputEvent::Change | InputEvent::Focus | InputEvent::Blur => cx.notify(),
                InputEvent::PressEnter { .. } => {}
            }),
        ];
        Self {
            application,
            filter,
            is_filter_focused: false,
            renaming: None,
            row_focus: HashMap::new(),
            dots_focus: HashMap::new(),
            row_with_focused_dots: None,
            shown_rows: Vec::new(),
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        }
    }

    fn receive(&mut self, event: &ApplicationEvent, place: InWindow<'_, '_, Self>) {
        if let ApplicationEvent::RenamingWanted(item) = event {
            self.start_renaming(*item, place);
        }
    }

    pub fn focus_shown_tab(&self, window: &mut Window, cx: &mut Context<Self>) {
        let shown_tab = self
            .application
            .read(cx)
            .workspace()
            .active_tab()
            .map(|tab| RowId::Tab(tab.id));
        let handle = shown_tab
            .and_then(|row| self.row_focus.get(&row))
            .or_else(|| {
                self.shown_rows
                    .first()
                    .and_then(|row| self.row_focus.get(row))
            })
            .cloned();
        if let Some(handle) = handle {
            window.focus(&handle, cx);
        }
    }

    fn colours(&self, cx: &Context<Self>) -> WindowColours {
        *self.application.read(cx).appearance().colours()
    }

    fn is_icon_only(&self, cx: &Context<Self>) -> bool {
        self.application.read(cx).has_icon_only_tab_bar()
    }

    fn update_application(
        &self,
        cx: &mut Context<Self>,
        update: impl FnOnce(&mut Application, &mut Context<Application>),
    ) {
        self.application.update(cx, update);
    }

    fn focus_of(&mut self, row: RowId, cx: &Context<Self>) -> FocusHandle {
        self.row_focus
            .entry(row)
            .or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone()
    }

    fn remember_shown_rows(&mut self, rows: &TabBarRows) {
        self.shown_rows = rows.ids_in_shown_order();
        self.row_focus
            .retain(|row, _| self.shown_rows.contains(row));
        self.dots_focus
            .retain(|row, _| self.shown_rows.contains(row));
    }

    fn change_workspace(
        &self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&Workspace) -> Workspace,
    ) {
        self.application
            .update(cx, |application, cx| application.change_with(change, cx));
    }

    fn opens_menu(&self, kind: MenuKind) -> impl Fn(Point<Pixels>, &mut gpui::App) + use<> {
        let application = self.application.clone();
        move |position, cx| {
            let wanted = WantedMenu { kind, position };
            application.update(cx, |_, cx| cx.emit(ApplicationEvent::MenuWanted(wanted)));
        }
    }

    fn has_keyboard(&self, row: RowId, window: &Window) -> bool {
        self.row_focus
            .get(&row)
            .is_some_and(|handle| handle.is_focused(window))
    }

    fn leave_on_escape(&self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if event.keystroke.key == "escape" {
            self.update_application(cx, |application, cx| application.give_keyboard_to_pane(cx));
        }
    }

    fn move_between_rows(&self, event: &KeyDownEvent, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        let focused_row = self
            .shown_rows
            .iter()
            .position(|row| self.has_keyboard(*row, window));
        let Some(focused_row) = focused_row else {
            return;
        };
        let next_row = match event.keystroke.key.as_str() {
            "down" => focused_row.checked_add(1),
            "up" => focused_row.checked_sub(1),
            _ => return,
        };
        let next_handle = next_row
            .and_then(|position| self.shown_rows.get(position))
            .and_then(|row| self.row_focus.get(row));
        if let Some(handle) = next_handle {
            window.focus(handle, cx);
        }
        cx.stop_propagation();
    }

    fn list(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let filter = self.filter.read(cx).value();
        let rows = TabBarRows::new(self.application.read(cx), &filter);
        self.remember_shown_rows(&rows);
        let is_icon_only = self.is_icon_only(cx);
        let side_padding = match is_icon_only {
            true => NARROW_LIST_PADDING,
            false => LIST_PADDING,
        };
        let waiting = self.waiting_bar(rows.waiting_agents, cx);
        let nothing_matches = rows.is_empty().then(|| self.nothing_matches(cx));
        let groups: Vec<AnyElement> = rows
            .groups
            .iter()
            .map(|group| self.group(group, cx))
            .collect();
        let loose_tabs: Vec<AnyElement> = rows
            .loose_tabs
            .iter()
            .map(|tab| self.tab(tab, cx))
            .collect();
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .id("tab-rows")
                    .role(Role::TabList)
                    .aria_label("Tabs")
                    .size_full()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .px(sized(side_padding))
                    .on_key_down(cx.listener(|tab_bar, event, window, cx| {
                        tab_bar.move_between_rows(event, InWindow { window, cx });
                    }))
                    .child(
                        div()
                            .flex_none()
                            .children(waiting)
                            .children(groups)
                            .children(loose_tabs)
                            .children(nothing_matches),
                    )
                    .child(self.ungroup_drop_area(cx)),
            )
            .vertical_scrollbar(&self.scroll)
            .into_any_element()
    }

    fn ungroup_drop_area(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let colours = self.colours(cx);
        div()
            .id("ungroup-drop-area")
            .flex_1()
            .min_h(sized(LIST_BOTTOM_PADDING))
            .drag_over::<DraggedTab>(move |style, _, _, _| marked_as_drop_place(style, &colours))
            .on_drop(cx.listener(|tab_bar, dragged: &DraggedTab, _, cx| {
                tab_bar
                    .change_workspace(cx, |workspace| workspace.with_tab_in_group(dragged.0, None));
            }))
    }

    fn waiting_bar(&self, waiting_agents: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        if waiting_agents == 0 {
            return None;
        }
        let colours = self.colours(cx);
        let is_icon_only = self.is_icon_only(cx);
        let text = waiting_text(waiting_agents);
        Some(
            div()
                .id("waiting-agents")
                .debug_selector(|| "waiting-agents".into())
                .focusable()
                .tab_stop(true)
                .role(Role::Button)
                .aria_label(text.clone())
                .flex()
                .items_center()
                .gap(sized(WAITING_BAR_GAP))
                .mb(sized(WAITING_BAR_GAP))
                .p(sized(WAITING_BAR_PADDING))
                .px(sized(LIST_PADDING))
                .rounded(sized(CORNER))
                .bg(colours.waiting_bar)
                .text_color(colours.statuses.needs_you)
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .when(is_icon_only, |bar| bar.justify_center().px_0())
                .focus_outline(&colours)
                .reacts_to_clicks(ClickLook::row_with_edge(
                    colours.statuses.needs_you,
                    &colours,
                ))
                .on_click(cx.listener(|tab_bar, _, _, cx| {
                    tab_bar.update_application(cx, Application::go_to_next_waiting);
                }))
                .child(
                    Mark::plain(AgentStatus::NeedsYou)
                        .drawn(&colours)
                        .size(sized(MARK_SIZE)),
                )
                .when(!is_icon_only, |bar| bar.child(text))
                .into_any_element(),
        )
    }

    fn nothing_matches(&self, cx: &mut Context<Self>) -> AnyElement {
        let colours = self.colours(cx);
        let clear = UnderlinedName {
            id: "clear-filter",
            label: "Clear",
        };
        div()
            .flex()
            .items_center()
            .gap(sized(NARROW_LIST_PADDING))
            .p(sized(EMPTY_TEXT_PADDING))
            .text_color(colours.quiet)
            .child("No tabs match.")
            .child(underlined_button(clear, &colours).on_click(cx.listener(
                |tab_bar, _, window, cx| {
                    tab_bar.clear_filter(window, cx);
                },
            )))
            .into_any_element()
    }

    fn clear_filter(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.filter
            .update(cx, |filter, cx| filter.set_value("", window, cx));
        cx.notify();
    }

    fn edge(&self, layout: TabBarLayout, cx: &mut Context<Self>) -> AnyElement {
        let colours = self.colours(cx);
        div()
            .id("tab-bar-edge")
            .debug_selector(|| "tab-bar-edge".into())
            .focusable()
            .tab_stop(true)
            .role(Role::Splitter)
            .aria_label("Resize the tab bar")
            .aria_numeric_value(layout.width)
            .absolute()
            .top_0()
            .right(sized(-EDGE_GRAB_WIDTH / 2.0))
            .w(sized(EDGE_GRAB_WIDTH))
            .h_full()
            .cursor_col_resize()
            .hover(|style| style.bg(colours.drop_area))
            .active(|style| style.bg(colours.accent))
            .focus_outline(&colours)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_drag(DraggedTabBarEdge, |_, _, _, cx| cx.new(|_| NothingToShow))
            .on_key_down(cx.listener(move |tab_bar, event: &KeyDownEvent, _, cx| {
                let step = match event.keystroke.key.as_str() {
                    "left" => -EDGE_KEY_STEP,
                    "right" => EDGE_KEY_STEP,
                    _ => return,
                };
                tab_bar.resize_to(layout.width + step, cx);
            }))
            .into_any_element()
    }

    pub fn move_edge_to(&self, drawn_width: Pixels, cx: &mut Context<Self>) {
        let zoom = self.application.read(cx).app_zoom();
        self.resize_to(f64::from(zoom.length_without_zoom(drawn_width)), cx);
    }

    fn resize_to(&self, width: f64, cx: &mut Context<Self>) {
        self.change_workspace(cx, |workspace| workspace.with_tab_bar_width(width));
    }
}

pub fn width_of_tab_bar(application: &Application) -> Pixels {
    if application.has_icon_only_tab_bar() {
        return ICON_ONLY_WIDTH;
    }
    Pixels::from(application.workspace().layout().tab_bar.width)
}

fn waiting_text(count: usize) -> String {
    if count == 1 {
        return "1 agent needs you".into();
    }
    format!("{count} agents need you")
}

impl Render for TabBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.is_filter_focused = self.filter.focus_handle(cx).is_focused(window);
        self.note_focused_dots(window);
        let colours = self.colours(cx);
        let layout = self.application.read(cx).workspace().layout().tab_bar;
        let is_icon_only = self.is_icon_only(cx);
        let application = self.application.read(cx);
        let width = application
            .app_zoom()
            .enlarge(width_of_tab_bar(application));
        let strip = notice_strip(&self.application, cx);
        div()
            .id("tab-bar")
            .role(Role::Navigation)
            .aria_label("Tab bar")
            .relative()
            .flex()
            .flex_none()
            .flex_col()
            .h_full()
            .w(width)
            .bg(colours.see_through.tab_bar)
            .border_r_1()
            .border_color(colours.line)
            .on_key_down(cx.listener(|tab_bar, event, _, cx| tab_bar.leave_on_escape(event, cx)))
            .child(self.tools(cx))
            .child(self.list(cx))
            .children(strip)
            .when(!is_icon_only, |tab_bar| {
                tab_bar.child(self.edge(layout, cx))
            })
    }
}
