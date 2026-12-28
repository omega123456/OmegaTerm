mod footer;
mod row;
mod view_rows;

use gpui::{
    AnyElement, App, AppContext as _, Context, Div, Entity, Focusable as _, FontWeight,
    InteractiveElement as _, IntoElement, Keystroke, ParentElement as _, Pixels, Render, Role,
    ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window,
    div, prelude::FluentBuilder as _, px,
};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{Sizable as _, WindowExt as _};
use omegaterm_engine::contract::remembered_state::WorktreeGrouping;

use crate::app_zoom::{drawn_length, sized};
use crate::appearance::{WindowColours, exact_colour};
use crate::application::state::Application;
use crate::application::worktrees::list_filter::WorktreeFilter;
use crate::icons::ControlIcon;
use crate::settings_panel::controls::{
    Choice, InlineSegments, SegmentLabel, SegmentLayout, SegmentedLook, inline_segmented,
};
use crate::window::in_window::InWindow;

use self::view_rows::{ListedSection, ListedWorktrees, RowId};
use super::controls::{SMALL_TEXT_SIZE, ToolLook, focus_outline, tool_button};
use super::framed_dialog::{FramedDialog, show_framed_dialog};
use super::held_enter::HearsReleasedEnter as _;
use super::revealing::RevealFocusedControl;

const SEARCH_LABEL: &str = "Search worktrees";
const WIDTH: f32 = 640.0;
const STACKED_TOOLS_WIDTH: f32 = 540.0;
const STACKED_STATUS_WIDTH: f32 = 470.0;
const HEIGHT_SHARE: f32 = 0.8;
const ROOM_OUTSIDE_LIST: f32 = 166.0;
const ROOM_FOR_STACKED_TOOLS: f32 = 44.0;
const HEADER_PADDING_Y: f32 = 12.0;
const HEADER_PADDING_RIGHT: f32 = 12.0;
const HEADER_GAP: f32 = 12.0;
const GROUP_BY_PULL: f32 = -4.0;
const TITLE_TEXT_SIZE: f32 = 15.0;
const CLOSE_ICON_PADDING: f32 = 5.0;
const SIDE_PADDING: f32 = 20.0;
const TOOLS_PADDING_TOP: f32 = 12.0;
const TOOLS_PADDING_BOTTOM: f32 = 8.0;
const TOOLS_GAP: f32 = 10.0;
const SEARCH_HEIGHT: f32 = 32.0;
const SEARCH_PADDING_X: f32 = 10.0;
const SEARCH_TEXT_SIZE: f32 = 13.0;
const CONTROL_CORNER: f32 = 6.0;
const LIST_SIDE_PADDING: f32 = 8.0;
const LIST_BOTTOM_PADDING: f32 = 10.0;
const EMPTY_PADDING_Y: f32 = 52.0;
const EMPTY_TITLE_SIZE: f32 = 14.0;
const EMPTY_TITLE_GAP: f32 = 4.0;

pub struct WorktreeListDialog {
    application: Entity<Application>,
    search: Entity<InputState>,
    scroll: ScrollHandle,
    selection: Selection,
    _subscriptions: [Subscription; 2],
}

#[derive(Default)]
struct Selection {
    selected: Option<VisibleRow>,
    reveal: bool,
}

#[derive(Clone, PartialEq)]
struct VisibleRow {
    id: RowId,
    scroll_position: usize,
}

impl WorktreeListDialog {
    pub fn new(
        application: &Entity<Application>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(SEARCH_LABEL));
        let subscriptions = [
            cx.observe(application, |_, _, cx| cx.notify()),
            cx.subscribe(&search, |dialog, _, event, cx| {
                dialog.search_event(event, cx)
            }),
        ];
        Self {
            application: application.clone(),
            search,
            scroll: ScrollHandle::new(),
            selection: Selection::default(),
            _subscriptions: subscriptions,
        }
    }

    pub fn show(view: &Entity<Self>, window: &mut Window, cx: &mut App) {
        show_framed_dialog(view, window, cx);
        let search = view.read(cx).search.clone();
        Self::focus_search(&search, window, cx);
    }

    fn focus_search(search: &Entity<InputState>, window: &mut Window, cx: &mut App) {
        let focus = search.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
    }

    fn search_event(&mut self, event: &InputEvent, cx: &mut Context<Self>) {
        match event {
            InputEvent::Change => {
                let search = self.search.read(cx).value();
                self.search_for(&search, cx);
            }
            InputEvent::PressEnter { .. } => self.use_selected_row(cx),
            InputEvent::Focus | InputEvent::Blur => {}
        }
        cx.notify();
    }

    fn search_for(&mut self, search: &str, cx: &mut Context<Self>) {
        self.selection = Selection::default();
        self.application.update(cx, |application, cx| {
            application.search_worktrees(search, cx)
        });
    }

    fn use_selected_row(&self, cx: &mut Context<Self>) {
        if let Some(selected) = &self.selection.selected {
            self.use_row(&selected.id, cx);
        }
    }

    fn use_row(&self, id: &RowId, cx: &mut Context<Self>) {
        self.application.update(cx, |application, cx| match id {
            RowId::Worktree(folder) => application.use_row_of_worktree(folder, cx),
            RowId::Project(folder) => application.retry_worktree_project(folder, cx),
        });
    }

    fn narrow(window: &Window, width: f32) -> bool {
        window.viewport_size().width < drawn_length(width, window)
    }

    fn grouping(&self, cx: &App) -> WorktreeGrouping {
        self.application.read(cx).remembered().worktree_grouping
    }

    fn filter(&self, cx: &App) -> WorktreeFilter {
        self.application
            .read(cx)
            .worktree_list()
            .map_or(WorktreeFilter::All, |list| list.filter)
    }

    fn colours(&self, cx: &App) -> WindowColours {
        let colours = *self.application.read(cx).appearance().colours();
        WindowColours {
            quiet: colours.group_mark(exact_colour(colours.quiet)),
            ..colours
        }
    }

    fn pick_grouping(&mut self, grouping: WorktreeGrouping, cx: &mut Context<Self>) {
        self.application.update(cx, |application, cx| {
            application.group_worktrees(grouping, cx)
        });
    }

    fn pick_filter(&mut self, filter: WorktreeFilter, cx: &mut Context<Self>) {
        if self.filter(cx) == filter {
            return;
        }
        self.selection = Selection::default();
        self.application.update(cx, |application, cx| {
            application.filter_worktrees(filter, cx)
        });
    }

    fn header(&self, has_rows: bool, place: Drawing<'_, '_>) -> Div {
        let Drawing { window, cx } = place;
        let colours = self.colours(cx);
        let application = self.application.clone();
        let close = tool_button(
            ToolLook {
                id: "close-worktrees".into(),
                icon: ControlIcon::Close,
                label: "Close".into(),
            },
            &colours,
        )
        .p(sized(CLOSE_ICON_PADDING))
        .on_click(move |_, window, cx| {
            window.close_dialog(cx);
            application.update(cx, Application::close_worktree_list);
        });
        let show_group_label = has_rows && !Self::narrow(window, STACKED_TOOLS_WIDTH);
        let title = div()
            .flex_1()
            .text_size(sized(TITLE_TEXT_SIZE))
            .font_weight(FontWeight::BOLD)
            .child(self.title(cx));
        div()
            .flex()
            .items_center()
            .gap(sized(HEADER_GAP))
            .w_full()
            .py(sized(HEADER_PADDING_Y))
            .pl(sized(SIDE_PADDING))
            .pr(sized(HEADER_PADDING_RIGHT))
            .border_b_1()
            .border_color(colours.line)
            .child(title)
            .when(show_group_label, |header| {
                header.child(quiet_line("Group by", &colours).mr(sized(GROUP_BY_PULL)))
            })
            .when(has_rows, |header| header.child(self.grouping_switch(cx)))
            .child(close)
    }

    fn grouping_switch(&self, cx: &Context<Self>) -> AnyElement {
        let colours = self.colours(cx);
        let grouping = self.grouping(cx);
        let style = InlineSegments {
            look: SegmentedLook {
                name: "Group by",
                colours: &colours,
            },
            layout: SegmentLayout::Snug,
        };
        let choices = [
            (WorktreeGrouping::State, "State"),
            (WorktreeGrouping::Project, "Project"),
        ]
        .map(|(value, label)| Choice {
            value,
            label,
            is_chosen: grouping == value,
        });
        inline_segmented(&style, choices, |value| {
            cx.listener(move |view, _, _, cx| view.pick_grouping(value, cx))
        })
        .into_any_element()
    }

    fn search_input(&self, colours: &WindowColours, is_focused: bool) -> Div {
        div()
            .debug_selector(|| "worktree-search".into())
            .min_w_0()
            .h(sized(SEARCH_HEIGHT))
            .rounded(sized(CONTROL_CORNER))
            .border_1()
            .border_color(colours.line)
            .when(is_focused, |field| field.shadow(focus_outline(colours)))
            .child(
                Input::new(&self.search)
                    .aria_label(SEARCH_LABEL)
                    .appearance(false)
                    .h_full()
                    .px(sized(SEARCH_PADDING_X))
                    .small()
                    .text_size(sized(SEARCH_TEXT_SIZE)),
            )
    }

    fn tools(&self, worktrees: &ListedWorktrees, place: Drawing<'_, '_>) -> Div {
        let Drawing { window, cx } = place;
        let colours = self.colours(cx);
        let is_focused = self.search.read(cx).focus_handle(cx).is_focused(window);
        let stack = Self::narrow(window, STACKED_TOOLS_WIDTH);
        let search = self
            .search_input(&colours, is_focused)
            .when(stack, |field| field.flex_none().w_full())
            .when(!stack, |field| field.flex_1());
        let style = InlineSegments {
            look: SegmentedLook {
                name: "Worktrees shown",
                colours: &colours,
            },
            layout: match stack {
                true => SegmentLayout::CompactEven,
                false => SegmentLayout::Snug,
            },
        };
        let current = self.filter(cx);
        let choices = WorktreeFilter::ALL.map(|filter| Choice {
            label: SegmentLabel {
                id: filter.label().into(),
                text: format!("{} {}", filter.label(), worktrees.count(filter)).into(),
            },
            is_chosen: filter == current,
            value: filter,
        });
        let filters = inline_segmented(&style, choices, |filter| {
            cx.listener(move |view, _, _, cx| view.pick_filter(filter, cx))
        });
        div()
            .flex()
            .gap(sized(TOOLS_GAP))
            .pt(sized(TOOLS_PADDING_TOP))
            .pb(sized(TOOLS_PADDING_BOTTOM))
            .px(sized(SIDE_PADDING))
            .when(stack, |tools| tools.flex_col())
            .when(!stack, |tools| tools.items_center())
            .child(search)
            .child(filters)
    }

    pub fn press_navigation_key(
        &mut self,
        keys: &Keystroke,
        place: InWindow<'_, '_, Self>,
    ) -> bool {
        let InWindow { window, cx } = place;
        let search_has_focus = self.search.read(cx).focus_handle(cx).is_focused(window);
        let moves_selection = matches!(keys.key.as_str(), "up" | "down" | "home" | "end");
        let handles_key = moves_selection && search_has_focus && !keys.modifiers.modified();
        if !handles_key {
            return false;
        }
        let worktrees = ListedWorktrees::of(self.application.read(cx));
        let sections = worktrees.sections(self.grouping(cx), self.filter(cx));
        let rows = visible_rows(&sections);
        let current = self
            .selection
            .selected
            .as_ref()
            .and_then(|selected| rows.iter().position(|row| row.id == selected.id));
        let Some(index) = keyboard_position(&keys.key, current, rows.len()) else {
            return true;
        };
        self.selection.selected = rows.get(index).cloned();
        self.selection.reveal = true;
        cx.notify();
        true
    }

    fn rows(&self, sections: &[ListedSection<'_>], place: Drawing<'_, '_>) -> AnyElement {
        let window = place.window;
        let children = sections
            .iter()
            .flat_map(|section| self.section_elements(section, place));
        let scroll = self.scroll.clone();
        div()
            .relative()
            .min_h_0()
            .on_action(move |request: &RevealFocusedControl, window, _| {
                request.scroll(&scroll, window)
            })
            .child(
                div()
                    .id("worktree-list")
                    .debug_selector(|| "worktree-list".into())
                    .role(Role::ListBox)
                    .aria_label("Worktrees")
                    .max_h(list_height(window))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .px(sized(LIST_SIDE_PADDING))
                    .pb(sized(LIST_BOTTOM_PADDING))
                    .children(children),
            )
            .vertical_scrollbar(&self.scroll)
            .into_any_element()
    }

    fn section_elements(
        &self,
        section: &ListedSection<'_>,
        place: Drawing<'_, '_>,
    ) -> Vec<AnyElement> {
        let Drawing { window, cx } = place;
        let show_hint = !Self::narrow(window, STACKED_TOOLS_WIDTH);
        let stacked = Self::narrow(window, STACKED_STATUS_WIDTH);
        let colours = self.colours(cx);
        let heading = row::heading(section, &colours, show_hint).into_any_element();
        let rows = section.rows.iter().map(|view| {
            let layout = row::RowLayout {
                view,
                colours: &colours,
                stacked,
            };
            self.draw_row(layout, cx)
        });
        std::iter::once(heading).chain(rows).collect()
    }

    fn empty(&self, has_rows: bool, cx: &App) -> Div {
        let search = self.search.read(cx).value();
        let (title, help) = match (has_rows, search.trim().is_empty()) {
            (false, _) => (
                "There are no worktrees to clean up.".into(),
                "Only projects with an open pane are listed.",
            ),
            (true, false) => (
                format!("No worktree matches “{search}”."),
                "Press Esc to clear the search.",
            ),
            (true, true) => (
                "Nothing here.".into(),
                "Choose All to see the other worktrees.",
            ),
        };
        let colours = self.colours(cx);
        div()
            .py(sized(EMPTY_PADDING_Y))
            .px(sized(SIDE_PADDING))
            .text_center()
            .child(
                div()
                    .text_size(sized(EMPTY_TITLE_SIZE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colours.ink)
                    .mb(sized(EMPTY_TITLE_GAP))
                    .child(title),
            )
            .child(div().text_color(colours.quiet).child(help))
    }

    fn select_row(&mut self, id: &RowId, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        let worktrees = ListedWorktrees::of(self.application.read(cx));
        let sections = worktrees.sections(self.grouping(cx), self.filter(cx));
        self.selection.selected = visible_rows(&sections)
            .into_iter()
            .find(|row| row.id == *id);
        Self::focus_search(&self.search, window, cx);
        cx.notify();
    }

    fn update_selection(&mut self, rows: &[VisibleRow]) {
        let previous = self.selection.selected.as_ref();
        let selected = match previous {
            Some(previous) => keep_selection(previous, rows),
            None => rows.first(),
        };
        self.selection.reveal |= previous != selected;
        self.selection.selected = selected.cloned();
        if !std::mem::take(&mut self.selection.reveal) {
            return;
        }
        let position = selected.map_or(0, |row| row.scroll_position);
        self.scroll.scroll_to_item(position);
    }
}

fn keep_selection<'rows>(
    previous: &VisibleRow,
    rows: &'rows [VisibleRow],
) -> Option<&'rows VisibleRow> {
    if let Some(kept) = rows.iter().find(|row| row.id == previous.id) {
        return Some(kept);
    }
    let nearby = rows.partition_point(|row| row.scroll_position < previous.scroll_position);
    rows.get(nearby).or_else(|| rows.last())
}

fn list_height(window: &Window) -> Pixels {
    let outside = match WorktreeListDialog::narrow(window, STACKED_TOOLS_WIDTH) {
        true => ROOM_OUTSIDE_LIST + ROOM_FOR_STACKED_TOOLS,
        false => ROOM_OUTSIDE_LIST,
    };
    (window.viewport_size().height * HEIGHT_SHARE - drawn_length(outside, window)).max(px(0.0))
}

fn keyboard_position(key: &str, current: Option<usize>, len: usize) -> Option<usize> {
    let last = len.checked_sub(1)?;
    let current = current.unwrap_or(0);
    match key {
        "up" => Some(current.saturating_sub(1)),
        "down" => Some(current.saturating_add(1).min(last)),
        "home" => Some(0),
        "end" => Some(last),
        _ => None,
    }
}

fn visible_rows(sections: &[ListedSection<'_>]) -> Vec<VisibleRow> {
    let mut position = 0;
    let mut rows = Vec::new();
    for section in sections {
        position += 1;
        for view in &section.rows {
            rows.push(VisibleRow {
                id: view.row.id.clone(),
                scroll_position: position,
            });
            position += 1;
        }
    }
    rows
}

fn quiet_line(text: impl Into<SharedString>, colours: &WindowColours) -> Div {
    div()
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colours.quiet)
        .child(text.into())
}

impl FramedDialog for WorktreeListDialog {
    fn title(&self, _cx: &App) -> SharedString {
        "Worktrees".into()
    }

    fn width(&self) -> f32 {
        WIDTH
    }

    fn draws_own_frame(&self) -> bool {
        true
    }

    fn application(&self) -> &Entity<Application> {
        &self.application
    }

    fn when_cancelled(application: &Entity<Application>, cx: &mut App) {
        application.update(cx, Application::close_worktree_list);
    }

    fn keep_open_on_cancel(view: &Entity<Self>, window: &mut Window, cx: &mut App) -> bool {
        let search = view.read(cx).search.clone();
        if search.read(cx).value().is_empty() {
            return false;
        }
        search.update(cx, |search, cx| search.set_value("", window, cx));
        view.update(cx, |dialog, cx| dialog.search_for("", cx));
        Self::focus_search(&search, window, cx);
        true
    }
}

#[derive(Clone, Copy)]
struct Drawing<'draw, 'view> {
    window: &'draw Window,
    cx: &'draw Context<'view, WorktreeListDialog>,
}

impl Render for WorktreeListDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let worktrees = ListedWorktrees::of(self.application.read(cx));
        let sections = worktrees.sections(self.grouping(cx), self.filter(cx));
        self.update_selection(&visible_rows(&sections));
        let has_rows = worktrees.count(WorktreeFilter::All) > 0;
        let place = Drawing { window, cx };
        let list = match sections.is_empty() {
            true => self.empty(has_rows, cx).into_any_element(),
            false => self.rows(&sections, place),
        };
        div()
            .hears_released_enter()
            .flex()
            .flex_col()
            .min_h_0()
            .child(self.header(has_rows, place))
            .when(has_rows, |body| body.child(self.tools(&worktrees, place)))
            .child(list)
            .child(footer::draw(self, has_rows, place))
    }
}
