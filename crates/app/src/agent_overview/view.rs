use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, Entity, FocusHandle, FontWeight, InteractiveElement as _,
    IntoElement as _, MouseButton, ParentElement as _, Role, Stateful,
    StatefulInteractiveElement as _, StyleRefinement, Styled as _, Window, div,
    prelude::FluentBuilder as _, px, relative,
};
use gpui_component::input::{Input, InputState};
use omegaterm_engine::contract::agents::AgentStatus;

use crate::app_zoom::{drawn_length, sized};
use crate::appearance::WindowColours;
use crate::application::pane_state::{PART_SEPARATOR, PaneState};
use crate::application::state::Application;
use crate::icons::{ControlIcon, control_icon};
use crate::tab_bar::row_text::time_in_status;
use crate::window::click_look::{ClickLook, ReactsToClicks as _, edge_inside};
use crate::window::controls::{FocusOutline as _, SMALL_TEXT_SIZE, focus_outline};
use crate::window::floating::deep_floating_shadow;
use crate::window::marks::{Mark, agent_mark, branch_mark};
use crate::window::revealing::ScrollsIntoView as _;

use super::model::{AgentItem, StatusFilter};

pub const SELECTED_TINT: f32 = 0.08;
pub const ACTIVE_CHIP_TINT: f32 = 0.08;
pub const SEARCH_LABEL: &str = "Find an agent";
pub const ROWS_PADDING: f32 = 6.0;

const PALETTE_WIDTH: f32 = 560.0;
const OUTER_MARGIN: f32 = 12.0;
const BOTH_SIDES: f32 = 2.0;
const TOP_OFFSET: f32 = 56.0;
const BOTTOM_MARGIN: f32 = 24.0;
const SHORT_TOP_OFFSET: f32 = 14.0;
const SHORT_BOTTOM_MARGIN: f32 = 14.0;
const SHORT_WINDOW_HEIGHT: f32 = 360.0;
const NARROW_FOOTER_WIDTH: f32 = 520.0;
const FRAME_CORNER: f32 = 12.0;

const SEARCH_HEIGHT: f32 = 48.0;
const SEARCH_TEXT_SIZE: f32 = 16.0;
const SEARCH_ICON_SIZE: f32 = 16.0;
const SEARCH_LEFT_PADDING: f32 = 16.0;
const SEARCH_RIGHT_PADDING: f32 = 10.0;
const SEARCH_GAP: f32 = 10.0;

const CHIP_GAP: f32 = 2.0;
const CHIP_ROW_PADDING: f32 = 10.0;
const CHIP_ROW_BOTTOM: f32 = 8.0;
const CHIP_TEXT_GAP: f32 = 6.0;
const CHIP_SIDE_PADDING: f32 = 9.0;
const CHIP_TOP_PADDING: f32 = 5.0;
const CHIP_CORNER: f32 = 6.0;

const ROW_HEIGHT: f32 = 48.0;
const ROW_GAP: f32 = 10.0;
const ROW_LEFT_PADDING: f32 = 10.0;
const ROW_RIGHT_PADDING: f32 = 12.0;
const ROW_TOP_PADDING: f32 = 6.0;
const ROW_CORNER: f32 = 8.0;
const SELECTED_EDGE_STRENGTH: f32 = 0.55;
const LOGO_SIZE: f32 = 20.0;
const MARK_SIZE: f32 = 14.0;
const DETAIL_GAP: f32 = 5.0;
const PROJECT_MAX_SHARE: f32 = 0.45;

const EMPTY_TOP_PADDING: f32 = 34.0;
const EMPTY_SIDE_PADDING: f32 = 20.0;
const EMPTY_TITLE_GAP: f32 = 4.0;
const EMPTY_CLOSE_GAP: f32 = 16.0;

const FOOTER_GAP: f32 = 16.0;
const FOOTER_SIDE_PADDING: f32 = 14.0;
const FOOTER_TOP_PADDING: f32 = 8.0;
const HINT_GAP: f32 = 6.0;
const CAP_GAP: f32 = 4.0;
const CAP_SIDE_PADDING: f32 = 6.0;
const CAP_BUTTON_SIDE_PADDING: f32 = 8.0;
const CAP_BUTTON_TOP_PADDING: f32 = 3.0;
const CAP_CORNER: f32 = 5.0;
const CAP_HEIGHT: f32 = 18.0;

pub(super) type CloseAction = Rc<dyn Fn(&mut App)>;

pub(super) struct PaletteFrame {
    pub focus: FocusHandle,
    pub close: CloseAction,
    pub colours: WindowColours,
}

pub(super) struct SearchBar<'a> {
    pub input: &'a Entity<InputState>,
    pub close_focus: FocusHandle,
    pub close: CloseAction,
}

pub(super) struct FilterChip {
    pub filter: StatusFilter,
    pub count: usize,
    pub is_active: bool,
    pub focus: FocusHandle,
}

pub(super) struct Row<'a> {
    pub application: &'a Application,
    pub item: &'a AgentItem,
    pub selected: bool,
}

pub(super) enum EmptyState {
    WithoutAgents {
        close_focus: FocusHandle,
        close: CloseAction,
    },
    SearchMiss(String),
    FilterMiss,
}

pub(super) fn is_short_window(window: &Window) -> bool {
    window.viewport_size().height < drawn_length(SHORT_WINDOW_HEIGHT, window)
}

pub(super) fn is_narrow_window(window: &Window) -> bool {
    window.viewport_size().width < drawn_length(NARROW_FOOTER_WIDTH, window)
}

impl PaletteFrame {
    pub fn around(self, parts: Vec<AnyElement>, window: &Window) -> AnyElement {
        let colours = &self.colours;
        let viewport = window.viewport_size();
        let is_short = is_short_window(window);
        let top_inset = match is_short {
            true => drawn_length(SHORT_TOP_OFFSET, window),
            false => drawn_length(TOP_OFFSET, window),
        };
        let bottom_inset = match is_short {
            true => drawn_length(SHORT_BOTTOM_MARGIN, window),
            false => drawn_length(BOTTOM_MARGIN, window),
        };
        let side_margin = drawn_length(OUTER_MARGIN * BOTH_SIDES, window);
        let width =
            drawn_length(PALETTE_WIDTH, window).min((viewport.width - side_margin).max(px(0.0)));
        let max_height = (viewport.height - top_inset - bottom_inset).max(px(0.0));
        let close_beside = Rc::clone(&self.close);
        let palette = div()
            .id("agents-overview-list")
            .debug_selector(|| "agents-overview-list".into())
            .role(Role::Dialog)
            .aria_label("Agents")
            .track_focus(&self.focus)
            .w(width)
            .max_h(max_height)
            .flex()
            .flex_col()
            .rounded(sized(FRAME_CORNER))
            .overflow_hidden()
            .border_1()
            .border_color(colours.floating.edge)
            .bg(colours.tab_bar)
            .text_color(colours.ink)
            .shadow(deep_floating_shadow(colours))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .children(parts);
        div()
            .id("around-agents-overview-list")
            .absolute()
            .inset_0()
            .flex()
            .justify_center()
            .items_start()
            .pt(top_inset)
            .pb(bottom_inset)
            .bg(colours.floating.veil)
            .occlude()
            .on_mouse_down(MouseButton::Left, move |_, _, cx| close_beside(cx))
            .child(palette)
            .into_any_element()
    }
}

pub(super) fn search_bar(bar: SearchBar<'_>, colours: &WindowColours) -> AnyElement {
    let icon = control_icon(ControlIcon::Search)
        .flex_none()
        .size(sized(SEARCH_ICON_SIZE))
        .text_color(colours.quiet);
    let field = Input::new(bar.input)
        .appearance(false)
        .aria_label(SEARCH_LABEL)
        .p_0()
        .text_size(sized(SEARCH_TEXT_SIZE))
        .text_color(colours.ink);
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(sized(SEARCH_GAP))
        .h(sized(SEARCH_HEIGHT))
        .pl(sized(SEARCH_LEFT_PADDING))
        .pr(sized(SEARCH_RIGHT_PADDING))
        .child(icon)
        .child(
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .h_full()
                .child(field),
        )
        .child(close_keycap(bar.close_focus, bar.close, colours))
        .into_any_element()
}

pub(super) fn filter_chips(chips: Vec<Stateful<Div>>, colours: &WindowColours) -> AnyElement {
    div()
        .flex()
        .flex_none()
        .flex_wrap()
        .gap(sized(CHIP_GAP))
        .px(sized(CHIP_ROW_PADDING))
        .pb(sized(CHIP_ROW_BOTTOM))
        .border_b_1()
        .border_color(colours.line)
        .children(chips)
        .into_any_element()
}

impl FilterChip {
    pub fn drawn(self, colours: &WindowColours) -> Stateful<Div> {
        let id = self.filter.id();
        let is_hot = self.filter == StatusFilter::NeedsYou && self.count > 0;
        let count_text = div()
            .when(is_hot, |count| {
                count
                    .text_color(colours.statuses.needs_you)
                    .font_weight(FontWeight::SEMIBOLD)
            })
            .child(self.count.to_string());
        let active_fill = colours.tab_bar.blend(colours.ink.opacity(ACTIVE_CHIP_TINT));
        div()
            .id(id)
            .debug_selector(move || id.into())
            .role(Role::Button)
            .aria_label(format!("{}, {}", self.filter.label(), self.count))
            .aria_selected(self.is_active)
            .focusable()
            .tab_stop(self.is_active)
            .track_focus(&self.focus)
            .focus_outline(colours)
            .flex()
            .flex_none()
            .items_center()
            .gap(sized(CHIP_TEXT_GAP))
            .px(sized(CHIP_SIDE_PADDING))
            .py(sized(CHIP_TOP_PADDING))
            .rounded(sized(CHIP_CORNER))
            .text_size(sized(SMALL_TEXT_SIZE))
            .when(self.is_active, |chip| {
                chip.bg(active_fill)
                    .text_color(colours.ink)
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
            })
            .when(!self.is_active, |chip| {
                chip.text_color(colours.quiet)
                    .reacts_to_clicks(ClickLook::button_without_border(colours))
            })
            .child(self.filter.label())
            .child(count_text)
    }
}

impl Row<'_> {
    pub fn drawn(&self) -> Option<Stateful<Div>> {
        let pane = self.application.pane(self.item.pane)?;
        let agent = &pane.agent.as_ref()?.agent;
        let colours = self.application.appearance().colours();
        let selector = format!("overview-pane-{}", self.item.pane);
        let elapsed = time_in_status(pane);
        let mark = Mark::of(pane, self.application.arc_turn())
            .drawn(colours)
            .size(sized(MARK_SIZE));
        let selected_fill = colours.tab_bar.blend(colours.accent.opacity(SELECTED_TINT));
        let selected_edge = colours.accent.opacity(SELECTED_EDGE_STRENGTH);
        Some(
            div()
                .id(selector.clone())
                .debug_selector(move || selector)
                .role(Role::Button)
                .aria_label(self.accessible_name()?)
                .aria_selected(self.selected)
                .when(!elapsed.is_empty(), |row| {
                    row.aria_description(format!("Time in status: {elapsed}"))
                })
                .focusable()
                .tab_stop(false)
                .focus_outline(colours)
                .scrolls_into_view()
                .flex()
                .flex_none()
                .items_center()
                .gap(sized(ROW_GAP))
                .min_h(sized(ROW_HEIGHT))
                .pl(sized(ROW_LEFT_PADDING))
                .pr(sized(ROW_RIGHT_PADDING))
                .py(sized(ROW_TOP_PADDING))
                .rounded(sized(ROW_CORNER))
                .when(self.selected, |row| {
                    row.bg(selected_fill)
                        .shadow(vec![edge_inside(selected_edge)])
                        .cursor_pointer()
                })
                .when(!self.selected, |row| {
                    row.reacts_to_clicks(row_click_look(colours))
                })
                .child(mark)
                .child(agent_mark(agent, LOGO_SIZE, colours))
                .child(self.middle(pane))
                .child(self.status_and_time(pane, elapsed)),
        )
    }

    pub fn accessible_name(&self) -> Option<String> {
        let pane = self.application.pane(self.item.pane)?;
        let agent = &pane.agent.as_ref()?.agent;
        let parts = [
            Some(pane.status().label().to_owned()),
            Some(self.item.task.clone()),
            Some(agent.name.clone()),
            Some(self.item.project_label.clone()),
            pane.branch.clone(),
            self.changed_files(),
        ];
        Some(parts.into_iter().flatten().collect::<Vec<_>>().join(", "))
    }

    fn changed_files(&self) -> Option<String> {
        let count = self
            .application
            .known_worktree_change_count(self.item.pane)?;
        Some(format!("{count} changed"))
    }

    fn middle(&self, pane: &PaneState) -> Div {
        let colours = self.application.appearance().colours();
        let is_quiet_title = matches!(pane.status(), AgentStatus::Idle | AgentStatus::Stopped);
        let headline = div()
            .truncate()
            .font_weight(FontWeight::SEMIBOLD)
            .when(is_quiet_title, |line| line.text_color(colours.quiet))
            .child(self.item.task.clone());
        div()
            .flex_1()
            .min_w_0()
            .child(headline)
            .child(self.place_line(pane))
    }

    fn place_line(&self, pane: &PaneState) -> Div {
        let colours = self.application.appearance().colours();
        let branch = pane.branch.as_deref();
        let changed = self.changed_files();
        let extra = branch
            .map(str::to_owned)
            .into_iter()
            .chain(changed)
            .collect::<Vec<_>>()
            .join(PART_SEPARATOR);
        let has_extra = !extra.is_empty();
        let project = div()
            .min_w_0()
            .truncate()
            .when(has_extra, |part| {
                part.flex_initial().max_w(relative(PROJECT_MAX_SHARE))
            })
            .when(!has_extra, |part| part.flex_1())
            .child(self.item.project_label.clone());
        div()
            .flex()
            .items_center()
            .gap(sized(DETAIL_GAP))
            .min_w_0()
            .text_size(sized(SMALL_TEXT_SIZE))
            .text_color(colours.quiet)
            .child(project)
            .when(branch.is_some(), |line| line.child(branch_mark(colours)))
            .when(has_extra, |line| {
                line.child(div().flex_1().min_w_0().truncate().child(extra))
            })
    }

    fn status_and_time(&self, pane: &PaneState, elapsed: String) -> Div {
        let colours = self.application.appearance().colours();
        let status = pane.status();
        div()
            .flex()
            .flex_none()
            .items_center()
            .text_size(sized(SMALL_TEXT_SIZE))
            .text_color(colours.quiet)
            .child(
                div()
                    .flex_none()
                    .text_color(colours.status_text(status))
                    .child(status.label()),
            )
            .when(!elapsed.is_empty(), |line| {
                line.child(
                    div()
                        .flex_none()
                        .child(format!("{PART_SEPARATOR}{elapsed}")),
                )
            })
    }
}

pub(super) fn empty_state(state: EmptyState, colours: &WindowColours) -> AnyElement {
    let (title, note, close_action) = match state {
        EmptyState::WithoutAgents { close_focus, close } => (
            "No agents yet".to_owned(),
            "Start Claude Code, Codex or Gemini CLI in a pane and it appears here.",
            Some(empty_close_row(close_focus, close, colours)),
        ),
        EmptyState::SearchMiss(query) => (
            format!("No agent matches “{query}”"),
            "Press Esc to clear the search.",
            None,
        ),
        EmptyState::FilterMiss => (
            "No agents here".to_owned(),
            "Choose another filter to see the rest.",
            None,
        ),
    };
    div()
        .id("overview-empty")
        .role(Role::Status)
        .aria_label(title.clone())
        .flex()
        .flex_col()
        .items_center()
        .px(sized(EMPTY_SIDE_PADDING))
        .py(sized(EMPTY_TOP_PADDING))
        .text_center()
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colours.quiet)
        .child(
            div()
                .mb(sized(EMPTY_TITLE_GAP))
                .text_color(colours.ink)
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(note)
        .children(close_action)
        .into_any_element()
}

pub(super) fn keyboard_guide(is_narrow: bool, colours: &WindowColours) -> AnyElement {
    let move_hint = div()
        .flex()
        .items_center()
        .gap(sized(HINT_GAP))
        .child(
            div()
                .flex()
                .items_center()
                .gap(sized(CAP_GAP))
                .child(keycap("↑", colours))
                .child(keycap("↓", colours)),
        )
        .child("Move");
    let open_hint = div()
        .flex()
        .items_center()
        .gap(sized(HINT_GAP))
        .child(keycap("↵", colours))
        .child("Go to pane");
    let filter_hint = (!is_narrow).then(|| {
        div()
            .ml_auto()
            .flex()
            .items_center()
            .gap(sized(HINT_GAP))
            .child(keycap("tab", colours))
            .child("Filters")
    });
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(sized(FOOTER_GAP))
        .px(sized(FOOTER_SIDE_PADDING))
        .py(sized(FOOTER_TOP_PADDING))
        .border_t_1()
        .border_color(colours.line)
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colours.quiet)
        .child(move_hint)
        .child(open_hint)
        .children(filter_hint)
        .into_any_element()
}

fn empty_close_row(
    close_focus: FocusHandle,
    close: CloseAction,
    colours: &WindowColours,
) -> AnyElement {
    div()
        .mt(sized(EMPTY_CLOSE_GAP))
        .flex()
        .items_center()
        .gap(sized(HINT_GAP))
        .child(close_keycap(close_focus, close, colours))
        .child("Close")
        .into_any_element()
}

fn close_keycap(
    close_focus: FocusHandle,
    close: CloseAction,
    colours: &WindowColours,
) -> Stateful<Div> {
    div()
        .id("close-agents")
        .debug_selector(|| "close-agents".into())
        .role(Role::Button)
        .aria_label("Close agents")
        .focusable()
        .tab_stop(true)
        .track_focus(&close_focus)
        .focus_outline(colours)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .px(sized(CAP_BUTTON_SIDE_PADDING))
        .py(sized(CAP_BUTTON_TOP_PADDING))
        .rounded(sized(CAP_CORNER))
        .border_1()
        .border_color(colours.line)
        .bg(colours.tab_bar.blend(colours.hover))
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colours.quiet)
        .reacts_to_clicks(ClickLook::button(colours))
        .on_click(move |_, _, cx| close(cx))
        .child("esc")
}

fn keycap(label: &'static str, colours: &WindowColours) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(sized(CAP_HEIGHT))
        .px(sized(CAP_SIDE_PADDING))
        .rounded(sized(CAP_CORNER))
        .border_1()
        .border_color(colours.line)
        .bg(colours.tab_bar.blend(colours.hover))
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colours.quiet)
        .child(label)
}

fn row_click_look(colours: &WindowColours) -> ClickLook {
    ClickLook {
        pointed_at: StyleRefinement::default().bg(colours.tab_bar.blend(colours.hover)),
        pressed: StyleRefinement::default()
            .bg(colours.terminal)
            .shadow(focus_outline(colours)),
    }
}
