use gpui::{
    AnyElement, Div, FontWeight, InteractiveElement as _, IntoElement as _, ParentElement as _,
    Role, Stateful, StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _,
};
use omegaterm_engine::contract::identifiers::PaneId;

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::pane_state::{PART_SEPARATOR, PaneState};
use crate::application::state::Application;
use crate::tab_bar::row_text::time_in_status;
use crate::window::click_look::{ClickLook, ReactsToClicks as _};
use crate::window::controls::{FocusOutline as _, SMALL_TEXT_SIZE};
use crate::window::marks::{Mark, agent_mark, branch_mark};
use crate::window::revealing::ScrollsIntoView as _;

const ROW_HEIGHT: f32 = 48.0;
const PADDING: f32 = 12.0;
const SMALL_PADDING: f32 = 6.0;
const GAP: f32 = 8.0;
const SMALL_GAP: f32 = 4.0;
const SELECTED_EDGE: f32 = 3.0;
const SELECTED_TINT: f32 = 0.12;
const LOGO_SIZE: f32 = 20.0;
const MARK_SIZE: f32 = 14.0;
const EMPTY_PADDING: f32 = 30.0;
const GUIDE_PADDING: f32 = 9.0;

pub(super) struct Row<'a> {
    pub application: &'a Application,
    pub pane: PaneId,
    pub project: &'a str,
    pub selected: bool,
}

impl Row<'_> {
    pub fn drawn(&self) -> Option<Stateful<Div>> {
        let pane = self.application.pane(self.pane)?;
        let agent = &pane.agent.as_ref()?.agent;
        let colours = self.application.appearance().colours();
        let selector = format!("overview-pane-{}", self.pane);
        let elapsed = time_in_status(pane);
        let edge = match self.selected {
            true => colours.accent,
            false => colours.raised,
        };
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
                .gap(sized(GAP))
                .min_h(sized(ROW_HEIGHT))
                .pl(sized(PADDING - SELECTED_EDGE))
                .pr(sized(PADDING))
                .py(sized(SMALL_PADDING))
                .border_l(sized(SELECTED_EDGE))
                .border_color(edge)
                .when(self.selected, |row| {
                    row.bg(colours.raised.blend(colours.accent.opacity(SELECTED_TINT)))
                })
                .reacts_to_clicks(ClickLook::floating_row(colours))
                .child(agent_mark(agent, LOGO_SIZE, colours))
                .child(self.lines(pane, elapsed)),
        )
    }

    pub fn accessible_name(&self) -> Option<String> {
        let pane = self.application.pane(self.pane)?;
        let agent = &pane.agent.as_ref()?.agent;
        let status = pane.status().label();
        let base = format!("{}, {}, {status}", agent.name, self.project);
        let parts = [Some(base), pane.branch.clone(), self.changed_files()];
        Some(parts.into_iter().flatten().collect::<Vec<_>>().join(", "))
    }

    fn changed_files(&self) -> Option<String> {
        let count = self.application.known_worktree_change_count(self.pane)?;
        Some(format!("Worktree: {count} changed"))
    }

    fn lines(&self, pane: &PaneState, elapsed: String) -> Div {
        let colours = self.application.appearance().colours();
        let status = pane.status();
        let mark = Mark::of(pane, self.application.arc_turn());
        let status = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(sized(SMALL_GAP))
            .text_size(sized(SMALL_TEXT_SIZE))
            .text_color(colours.mark(status))
            .child(mark.drawn(colours).size(sized(MARK_SIZE)))
            .child(status.label());
        div()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(sized(GAP))
                    .child(
                        div()
                            .flex_1()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(pane.title()),
                    )
                    .child(status),
            )
            .child(self.details(pane, elapsed))
    }

    fn details(&self, pane: &PaneState, elapsed: String) -> Div {
        let colours = self.application.appearance().colours();
        let branch = pane.branch.as_ref();
        let details = branch
            .cloned()
            .into_iter()
            .chain(self.changed_files())
            .collect::<Vec<_>>()
            .join(PART_SEPARATOR);
        div()
            .flex()
            .items_center()
            .gap(sized(SMALL_GAP))
            .text_size(sized(SMALL_TEXT_SIZE))
            .text_color(colours.quiet)
            .when(branch.is_some(), |line| line.child(branch_mark(colours)))
            .child(div().flex_1().truncate().child(details))
            .child(div().flex_none().child(elapsed))
    }
}

pub(super) fn project_heading(label: &str, first_pane: PaneId) -> AnyElement {
    div()
        .id(format!("overview-project-{first_pane}"))
        .role(Role::Heading)
        .aria_label(label.to_owned())
        .px(sized(PADDING))
        .pt(sized(GAP))
        .pb(sized(SMALL_GAP))
        .truncate()
        .font_weight(FontWeight::SEMIBOLD)
        .child(label.to_owned())
        .into_any_element()
}

pub(super) fn empty(query: &str, has_agents: bool, colours: &WindowColours) -> AnyElement {
    let (title, note) = match has_agents {
        true => (
            format!("No matches for “{query}”"),
            "Clear the filter to see all open agents.",
        ),
        false => (
            "No agents in open panes".into(),
            "Start an agent in a terminal pane. It will appear here.",
        ),
    };
    div()
        .id("overview-empty")
        .role(Role::Status)
        .aria_label(title.clone())
        .px(sized(GAP))
        .py(sized(EMPTY_PADDING))
        .text_center()
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colours.quiet)
        .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
        .child(note)
        .into_any_element()
}

pub(super) fn keyboard_guide(has_matches: bool, colours: &WindowColours) -> AnyElement {
    div()
        .flex()
        .flex_none()
        .justify_between()
        .gap(sized(SMALL_GAP))
        .px(sized(PADDING))
        .py(sized(GUIDE_PADDING))
        .border_t_1()
        .border_color(colours.line)
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colours.quiet)
        .child(div().children(has_matches.then_some("↑ ↓  Move    Enter  Open pane")))
        .child(div().flex_none().child("Esc  Close"))
        .into_any_element()
}
