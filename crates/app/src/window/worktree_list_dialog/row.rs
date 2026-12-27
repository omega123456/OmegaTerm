use gpui::{
    AnyElement, Context, Div, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Role, StatefulInteractiveElement as _, Styled as _, Svg, div,
    prelude::FluentBuilder as _, svg,
};
use omegaterm_engine::contract::agents::AgentStatus;

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::bundled_assets::own_icon_path;
use crate::icons::status_mark;
use crate::window::controls::text_button;
use crate::window::in_window::InWindow;
use crate::window::whole_name::with_tooltip;

use super::view_rows::{ListedSection, RowId, RowMark, ViewRow};
use super::{WorktreeListDialog, quiet_line};

const MARK_SIZE: f32 = 14.0;
const ROW_HEIGHT: f32 = 36.0;
const STACKED_ROW_HEIGHT: f32 = 44.0;
const STACKED_PADDING_Y: f32 = 5.0;
const ROW_GAP: f32 = 10.0;
const NAME_GAP: f32 = 8.0;
const HEADING_GAP: f32 = 8.0;
const HEADING_PADDING_X: f32 = 12.0;
const HEADING_PADDING_TOP: f32 = 14.0;
const HEADING_PADDING_BOTTOM: f32 = 5.0;
const ROW_PADDING_LEFT: f32 = 12.0;
const ROW_PADDING_RIGHT: f32 = 4.0;
const ACTION_WIDTH: f32 = 88.0;
const ACTION_HEIGHT: f32 = 28.0;
const ACTION_PADDING_X: f32 = 9.0;
const ACTION_TEXT_SIZE: f32 = 12.5;
const STATUS_WIDTH: f32 = 220.0;
const CORNER: f32 = 6.0;
const SELECTED_EDGE: f32 = 3.0;
const SELECTED_BAR_INSET: f32 = 6.0;
const SELECTED_BAR_CORNER: f32 = 2.0;
const SELECTED_FILL: f32 = 0.13;
const ROW_GROUP: &str = "cleanup-worktree-row";

pub fn heading(section: &ListedSection<'_>, colours: &WindowColours, show_hint: bool) -> Div {
    let title = quiet_line(section.title.to_owned(), colours)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(colours.ink)
        .truncate();
    let hint = section
        .hint
        .as_ref()
        .filter(|_| show_hint)
        .map(|hint| quiet_line(hint.clone(), colours).ml_auto().truncate());
    div()
        .flex()
        .items_baseline()
        .min_w_0()
        .gap(sized(HEADING_GAP))
        .px(sized(HEADING_PADDING_X))
        .pt(sized(HEADING_PADDING_TOP))
        .pb(sized(HEADING_PADDING_BOTTOM))
        .child(title)
        .child(quiet_line(section.rows.len().to_string(), colours).flex_none())
        .children(hint)
}

pub(super) struct RowLayout<'rows> {
    pub view: &'rows ViewRow<'rows>,
    pub colours: &'rows WindowColours,
    pub stacked: bool,
}

impl WorktreeListDialog {
    pub(super) fn draw_row(&self, layout: RowLayout<'_>, cx: &Context<Self>) -> AnyElement {
        let RowLayout {
            view,
            colours,
            stacked,
        } = layout;
        let row = view.row;
        let id = row.id.clone();
        let path = match &id {
            RowId::Worktree(path) | RowId::Project(path) => path,
        };
        let is_selected = self
            .selection
            .selected
            .as_ref()
            .is_some_and(|selected| selected.id == id);
        let hover = colours.hover;
        let selector = format!("worktree-{}", row.name);
        let spoken = spoken_name(view);
        let details = RowDetails {
            colours,
            stacked,
            is_selected,
        };
        with_tooltip(
            div().id(path.to_string_lossy().into_owned()),
            path.display().to_string(),
        )
        .debug_selector(move || selector)
        .role(Role::ListBoxOption)
        .aria_label(format!("{spoken}, {}", row.note))
        .aria_selected(is_selected)
        .group(ROW_GROUP)
        .relative()
        .flex()
        .items_center()
        .gap(sized(ROW_GAP))
        .min_w_0()
        .min_h(sized(match stacked {
            true => STACKED_ROW_HEIGHT,
            false => ROW_HEIGHT,
        }))
        .rounded(sized(CORNER))
        .pl(sized(ROW_PADDING_LEFT))
        .pr(sized(ROW_PADDING_RIGHT))
        .when(stacked, |row| row.py(sized(STACKED_PADDING_Y)))
        .hover(move |style| style.bg(hover))
        .when(is_selected, |row| {
            row.bg(colours.accent.opacity(SELECTED_FILL))
                .child(selected_bar(colours))
        })
        .on_click(cx.listener(move |dialog, _, window, cx| {
            dialog.select_row(&id, InWindow { window, cx });
        }))
        .child(mark(row.mark, colours))
        .child(row_name(view, &details))
        .when(!stacked, |row| row.children(status(view, &details)))
        .children(row_action(view, &details, cx))
        .into_any_element()
    }
}

fn selected_bar(colours: &WindowColours) -> Div {
    div()
        .absolute()
        .top(sized(SELECTED_BAR_INSET))
        .bottom(sized(SELECTED_BAR_INSET))
        .left_0()
        .w(sized(SELECTED_EDGE))
        .rounded(sized(SELECTED_BAR_CORNER))
        .bg(colours.accent)
}

fn row_action(
    view: &ViewRow<'_>,
    details: &RowDetails<'_>,
    cx: &Context<WorktreeListDialog>,
) -> Option<Div> {
    let colours = *details.colours;
    let button = view.row.action.map(|label| {
        let id = view.row.id.clone();
        let selector = format!("{label}: {}", view.row.name);
        text_button(selector, label, &colours)
            .h(sized(ACTION_HEIGHT))
            .px(sized(ACTION_PADDING_X))
            .text_size(sized(ACTION_TEXT_SIZE))
            .font_weight(FontWeight::NORMAL)
            .whitespace_nowrap()
            .aria_label(format!("{label}, {}", spoken_name(view)))
            .border_color(Hsla::transparent_black())
            .text_color(colours.quiet)
            .group_hover(ROW_GROUP, move |style| {
                style
                    .border_color(colours.floating.edge)
                    .text_color(colours.ink)
            })
            .when(details.is_selected, |button| {
                button
                    .border_color(colours.floating.edge)
                    .text_color(colours.ink)
            })
            .on_click(cx.listener(move |dialog, _, window, cx| {
                cx.stop_propagation();
                dialog.select_row(&id, InWindow { window, cx });
                dialog.use_row(&id, cx);
            }))
    });
    if details.stacked && button.is_none() {
        return None;
    }
    Some(
        div()
            .flex()
            .flex_none()
            .justify_end()
            .when(!details.stacked, |cell| cell.w(sized(ACTION_WIDTH)))
            .children(button),
    )
}

struct RowDetails<'look> {
    colours: &'look WindowColours,
    stacked: bool,
    is_selected: bool,
}

fn spoken_name(view: &ViewRow<'_>) -> String {
    match view.project {
        Some(project) => format!("{}, {project}", view.row.name),
        None => view.row.name.clone(),
    }
}

fn row_name(view: &ViewRow<'_>, details: &RowDetails<'_>) -> Div {
    let colours = details.colours;
    let project_colour = match details.is_selected {
        true => colours.ink,
        false => colours.quiet,
    };
    let name = div()
        .min_w_0()
        .truncate()
        .font_weight(FontWeight::SEMIBOLD)
        .child(view.row.name.clone());
    let project = view.project.map(|name| {
        div()
            .flex_none()
            .text_color(project_colour)
            .child(name.to_owned())
    });
    let names = div()
        .flex()
        .items_baseline()
        .gap(sized(NAME_GAP))
        .min_w_0()
        .child(name)
        .children(project);
    div()
        .flex()
        .flex_1()
        .flex_col()
        .min_w_0()
        .child(names)
        .when(details.stacked, |name| name.children(status(view, details)))
}

fn status(view: &ViewRow<'_>, details: &RowDetails<'_>) -> Option<Div> {
    let note = match (view.row.mark, view.project) {
        (RowMark::Clean, Some(_)) => return None,
        (RowMark::Open, Some(_)) if view.row.note == "Open" => return None,
        (RowMark::Clean, None) => "Clean",
        (RowMark::Locked, _) if view.row.note.starts_with("Locked by git.") => "Locked by git",
        _ => &view.row.note,
    };
    let colours = details.colours;
    let colour = match view.row.mark {
        RowMark::HasWork => colours.statuses.needs_you,
        RowMark::Failed => colours.statuses.failed,
        _ if details.is_selected => colours.ink,
        _ => colours.quiet,
    };
    Some(
        quiet_line(note.to_owned(), colours)
            .text_color(colour)
            .truncate()
            .when(!details.stacked, |status| {
                status.flex_none().max_w(sized(STATUS_WIDTH)).text_right()
            }),
    )
}

fn mark(kind: RowMark, colours: &WindowColours) -> Svg {
    let (icon, colour) = match kind {
        RowMark::Clean => (status_mark(AgentStatus::Done), colours.statuses.done),
        RowMark::HasWork => (
            status_mark(AgentStatus::NeedsYou),
            colours.statuses.needs_you,
        ),
        RowMark::Open => (svg().path(own_icon_path("tab/prompt.svg")), colours.accent),
        RowMark::Checking | RowMark::Removing | RowMark::RemovingSingle | RowMark::BeingCreated => {
            (status_mark(AgentStatus::Working), colours.accent)
        }
        RowMark::Waiting => (status_mark(AgentStatus::Idle), colours.quiet),
        RowMark::Locked => (svg().path(own_icon_path("control/lock.svg")), colours.quiet),
        RowMark::Missing => (status_mark(AgentStatus::Stopped), colours.quiet),
        RowMark::Unknown => (status_mark(AgentStatus::MayBeWaiting), colours.quiet),
        RowMark::Failed => (status_mark(AgentStatus::Failed), colours.statuses.failed),
    };
    icon.size(sized(MARK_SIZE)).flex_none().text_color(colour)
}
