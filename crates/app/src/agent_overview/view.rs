use gpui::{
    AnyElement, Div, Entity, FocusHandle, FontWeight, InteractiveElement as _, IntoElement as _,
    ParentElement as _, Stateful, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, relative,
};
use gpui_component::input::InputState;
use omegaterm_engine::contract::agents::AgentStatus;

use crate::app_zoom::{drawn_length, sized};
use crate::appearance::WindowColours;
use crate::application::pane_state::{PART_SEPARATOR, PaneState};
use crate::application::state::Application;
use crate::tab_bar::row_text::time_in_status;
use crate::window::controls::{FocusOutline as _, SMALL_TEXT_SIZE};
use crate::window::marks::{Mark, agent_mark, branch_mark};
use crate::window::search_popup::{
    CloseAction, CloseKeycap, EmptyMessage, EmptyPadding, FilterChip, KeycapLook, PopupFrame,
    PopupNames, PopupPlace, PopupRow, SearchBar, footer_area, hint, keycap,
};

use super::model::{AgentItem, StatusFilter};

pub const SEARCH_LABEL: &str = "Find an agent";

const NAMES: PopupNames = PopupNames {
    list: "agents-overview-list",
    surroundings: "around-agents-overview-list",
    label: "Agents",
};
const PLACE: PopupPlace = PopupPlace {
    width: 560.0,
    top_offset: 56.0,
};
const NARROW_FOOTER_WIDTH: f32 = 520.0;

const ROW_HEIGHT: f32 = 48.0;
const ROW_GAP: f32 = 10.0;
const ROW_LEFT_PADDING: f32 = 10.0;
const ROW_RIGHT_PADDING: f32 = 12.0;
const ROW_TOP_PADDING: f32 = 6.0;
const LOGO_SIZE: f32 = 20.0;
const MARK_SIZE: f32 = 14.0;
const DETAIL_GAP: f32 = 5.0;
const PROJECT_MAX_SHARE: f32 = 0.45;

const EMPTY_PADDING: EmptyPadding = EmptyPadding {
    side: 20.0,
    top: 34.0,
};
const EMPTY_CLOSE_GAP: f32 = 16.0;

const FOOTER_GAP: f32 = 16.0;
const CAP_GAP: f32 = 4.0;
const CAP_HEIGHT: f32 = 18.0;

pub(super) struct Closing {
    pub focus: FocusHandle,
    pub close: CloseAction,
}

pub(super) struct StatusChip {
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
    WithoutAgents(Closing),
    SearchMiss(String),
    FilterMiss,
}

pub(super) fn is_narrow_window(window: &Window) -> bool {
    window.viewport_size().width < drawn_length(NARROW_FOOTER_WIDTH, window)
}

pub(super) fn frame(closing: Closing, colours: WindowColours) -> PopupFrame {
    PopupFrame {
        names: NAMES,
        place: PLACE,
        focus: closing.focus,
        close: closing.close,
        colours,
    }
}

pub(super) fn search_bar(
    input: &Entity<InputState>,
    closing: Closing,
    colours: &WindowColours,
) -> AnyElement {
    let bar = SearchBar {
        input,
        label: SEARCH_LABEL,
        close_button: close_keycap(closing, colours).into_any_element(),
    };
    bar.drawn(colours).into_any_element()
}

impl StatusChip {
    pub fn drawn(self, colours: &WindowColours) -> Stateful<Div> {
        let chip = FilterChip {
            id: self.filter.id(),
            label: self.filter.label(),
            count: self.count,
            is_active: self.is_active,
            is_urgent: self.filter == StatusFilter::NeedsYou && self.count > 0,
        };
        chip.drawn(colours)
            .focusable()
            .tab_stop(self.is_active)
            .track_focus(&self.focus)
            .focus_outline(colours)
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
        let look = PopupRow {
            selector,
            accessible_name: self.accessible_name()?.into(),
            is_selected: self.selected,
        };
        Some(
            look.drawn(colours)
                .when(!elapsed.is_empty(), |row| {
                    row.aria_description(format!("Time in status: {elapsed}"))
                })
                .focusable()
                .tab_stop(false)
                .focus_outline(colours)
                .gap(sized(ROW_GAP))
                .min_h(sized(ROW_HEIGHT))
                .pl(sized(ROW_LEFT_PADDING))
                .pr(sized(ROW_RIGHT_PADDING))
                .py(sized(ROW_TOP_PADDING))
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
    match state {
        EmptyState::WithoutAgents(closing) => empty_message(
            "No agents yet".into(),
            "Start Claude Code, Codex or Gemini CLI in a pane and it appears here.",
        )
        .drawn(colours)
        .child(empty_close_row(closing, colours))
        .into_any_element(),
        EmptyState::SearchMiss(query) => empty_message(
            format!("No agent matches “{query}”"),
            "Press Esc to clear the search.",
        )
        .drawn(colours)
        .into_any_element(),
        EmptyState::FilterMiss => empty_message(
            "No agents here".into(),
            "Choose another filter to see the rest.",
        )
        .drawn(colours)
        .into_any_element(),
    }
}

fn empty_message(title: String, note: &'static str) -> EmptyMessage {
    EmptyMessage {
        id: "overview-empty",
        title: title.into(),
        note: note.into(),
        padding: EMPTY_PADDING,
    }
}

pub(super) fn keyboard_guide(is_narrow: bool, colours: &WindowColours) -> AnyElement {
    let look = KeycapLook {
        height: CAP_HEIGHT,
        colours,
    };
    let arrows = div()
        .flex()
        .items_center()
        .gap(sized(CAP_GAP))
        .child(keycap("↑", &look))
        .child(keycap("↓", &look));
    let filter_hint = (!is_narrow).then(|| hint(keycap("tab", &look), "Filters").ml_auto());
    footer_area(colours)
        .items_center()
        .gap(sized(FOOTER_GAP))
        .child(hint(arrows, "Move"))
        .child(hint(keycap("↵", &look), "Go to pane"))
        .children(filter_hint)
        .into_any_element()
}

fn empty_close_row(closing: Closing, colours: &WindowColours) -> AnyElement {
    hint(close_keycap(closing, colours), "Close")
        .mt(sized(EMPTY_CLOSE_GAP))
        .into_any_element()
}

fn close_keycap(closing: Closing, colours: &WindowColours) -> Stateful<Div> {
    let keycap = CloseKeycap {
        id: "close-agents",
        label: "Close agents",
        close: closing.close,
    };
    keycap
        .drawn(colours)
        .tab_stop(true)
        .track_focus(&closing.focus)
}
