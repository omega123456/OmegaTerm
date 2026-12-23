use std::sync::Arc;

use gpui::{
    AnyElement, ClickEvent, Context, Div, ElementId, FontWeight, InteractiveElement as _,
    IntoElement as _, MouseButton, MouseDownEvent, ParentElement as _, Role, Stateful,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _,
};
use omegaterm_engine::contract::agents::{AgentDescription, AgentStatus};
use omegaterm_engine::contract::identifiers::TabId;
use omegaterm_engine::contract::settings::TabRows;
use omegaterm_engine::workspace::state::Workspace;

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::events::{MenuKind, RenamedItem};
use crate::icons::tab_icon;
use crate::window::click_look::{ClickLook, ReactsToClicks as _};
use crate::window::controls::{
    FocusOutline as _, KeepsPressFromRow as _, SMALL_TEXT_SIZE, ToolName, chevron, tool_frame,
};
use crate::window::in_window::InWindow;
use crate::window::marks::{Mark, agent_mark};
use crate::window::title_line::{TitleLine, TitleLinePlace};

use super::dragging::{DraggedTab, marked_as_drop_place, preview_named};
use super::row_line::RowLine;
use super::rows::{PaneRow, RowId, TabPicture, TabRow};
use super::{CORNER, DOUBLE_CLICK, TabBar};

const TWO_LINE_HEIGHT: f32 = 44.0;
const ONE_LINE_HEIGHT: f32 = 32.0;
const PANE_ROW_HEIGHT: f32 = 28.0;
const PANE_ROW_INDENT: f32 = 42.0;
const PANE_ROWS_GAP: f32 = 4.0;
const ROW_PADDING: f32 = 8.0;
const ICON_GAP: f32 = 10.0;
const ICON_FRAME: f32 = 24.0;
const ICON_SIZE: f32 = 20.0;
const AGENT_BESIDE_SIZE: f32 = 20.0;
const MARK_GAP: f32 = 6.0;
const SMALL_MARK_SIZE: f32 = 12.0;
const MARK_SIZE: f32 = 14.0;
const SHOWN_LINE_WIDTH: f32 = 2.0;
const SHOWN_LINE_INSET: f32 = 6.0;
const UNFOLD_WIDTH: f32 = 36.0;
const GAP_BETWEEN_MARKS: f32 = 4.0;
const NARROWEST_WITH_AGENTS_BESIDE: f64 = 220.0;
const BADGE_OFFSET: f32 = -5.0;

impl TabBar {
    pub(super) fn tab(&mut self, row: &TabRow, cx: &mut Context<Self>) -> AnyElement {
        let colours = self.colours(cx);
        let is_icon_only = self.is_icon_only(cx);
        let id = row.id;
        let pane_rows: Vec<AnyElement> = row
            .panes
            .iter()
            .map(|pane| self.pane_row(pane, cx))
            .collect();
        let shows_pane_rows = !is_icon_only && !pane_rows.is_empty();
        let has_marks = !self.marks_at_the_end(row, cx).is_empty();
        let unfold = self.unfold_button(row, cx);
        let shows_buttons = self.shows_row_buttons(RenamedItem::Tab(id), cx);
        let frame = RowLine {
            row: RowId::Tab(id),
            name: row.name.clone(),
            shows_buttons,
            has_something_at_the_end: has_marks || unfold.is_some(),
        };
        let line = self
            .row_line(&frame, cx)
            .when(row.is_shown, |line| {
                line.bg(colours.raised).child(shown_line(&colours))
            })
            .on_drag(DraggedTab(id), preview_named(row.name.clone(), colours))
            .drag_over::<DraggedTab>(move |style, _, _, _| marked_as_drop_place(style, &colours))
            .on_drop(cx.listener(move |tab_bar, dragged: &DraggedTab, _, cx| {
                let moved = dragged.0;
                tab_bar.change_workspace(cx, |workspace| workspace.with_tab_before(moved, id));
            }))
            .child(self.tab_main(row, cx))
            .when(shows_buttons, |line| {
                line.children(unfold).child(self.three_dots(frame, cx))
            });
        div()
            .child(line)
            .when(shows_pane_rows, |tab| {
                tab.child(div().mb(sized(PANE_ROWS_GAP)).children(pane_rows))
            })
            .into_any_element()
    }

    fn tab_main(&mut self, row: &TabRow, cx: &mut Context<Self>) -> Stateful<Div> {
        let colours = self.colours(cx);
        let is_icon_only = self.is_icon_only(cx);
        let has_one_line = self.application.read(cx).settings().look.tab_rows == TabRows::OneLine;
        let height = match has_one_line {
            true => ONE_LINE_HEIGHT,
            false => TWO_LINE_HEIGHT,
        };
        let id = row.id;
        let focus = self.focus_of(RowId::Tab(id), cx);
        let text = self.tab_text(row, cx);
        let marks = self.marks_at_the_end(row, cx);
        let shows_buttons = self.shows_row_buttons(RenamedItem::Tab(id), cx);
        let has_unfold_button = shows_buttons && row.has_several_panes();
        div()
            .id(ElementId::NamedInteger("tab".into(), id.number()))
            .track_focus(&focus)
            .role(Role::Tab)
            .aria_label(row.accessible_name())
            .aria_selected(row.is_shown)
            .debug_selector(move || format!("tab-{}", id.number()))
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(sized(ICON_GAP))
            .h(sized(height))
            .px(sized(ROW_PADDING))
            .when(has_unfold_button, |main| main.pr_0())
            .rounded(sized(CORNER))
            .when(is_icon_only, |main| main.justify_center().px_0())
            .focus_outline(&colours)
            .shows_pressing(ClickLook::row(&colours))
            .on_click(cx.listener(move |tab_bar, event: &ClickEvent, window, cx| {
                match event.click_count() {
                    DOUBLE_CLICK => tab_bar.rename_tab(id, InWindow { window, cx }),
                    _ => tab_bar.show_tab(id, cx),
                }
            }))
            .child(tab_picture(row, is_icon_only, &colours))
            .when(!is_icon_only, |main| {
                main.child(text)
                    .when(!marks.is_empty(), |main| main.child(marks.drawn(&colours)))
            })
    }

    fn marks_at_the_end<'row>(&self, row: &'row TabRow, cx: &Context<Self>) -> MarksAtTheEnd<'row> {
        let application = self.application.read(cx);
        let has_one_line = application.settings().look.tab_rows == TabRows::OneLine;
        let shows_status = has_one_line && row.mark.status != AgentStatus::Idle;
        let has_room_for_agents =
            application.workspace().layout().tab_bar.width >= NARROWEST_WITH_AGENTS_BESIDE;
        let agents = match has_room_for_agents {
            true => row.agents_beside.as_slice(),
            false => &[],
        };
        MarksAtTheEnd {
            status: shows_status.then_some(row.mark),
            agents,
        }
    }

    fn tab_text(&self, row: &TabRow, cx: &mut Context<Self>) -> AnyElement {
        let colours = self.colours(cx);
        let has_one_line = self.application.read(cx).settings().look.tab_rows == TabRows::OneLine;
        let tab = row.id;
        let name = self
            .name_field(RenamedItem::Tab(tab), cx)
            .unwrap_or_else(|| {
                div()
                    .debug_selector(move || format!("tab-name-{}", tab.number()))
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(row.name.clone())
                    .into_any_element()
            });
        div()
            .flex()
            .flex_1()
            .flex_col()
            .min_w_0()
            .child(name)
            .when(!has_one_line, |text| text.child(second_line(row, &colours)))
            .into_any_element()
    }

    fn unfold_button(&self, row: &TabRow, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !row.has_several_panes() {
            return None;
        }
        let colours = self.colours(cx);
        let id = row.id;
        let lists_panes = row.lists_panes;
        let unfold = move |workspace: &Workspace| workspace.with_panes_listed(id, !lists_panes);
        let name = ToolName {
            id: ElementId::NamedInteger("unfold".into(), id.number()),
            label: format!("Show panes of {}", row.name).into(),
        };
        Some(
            tool_frame(name, &colours)
                .w(sized(UNFOLD_WIDTH))
                .text_size(sized(SMALL_TEXT_SIZE))
                .aria_expanded(lists_panes)
                .keeps_press_from_row()
                .on_click(
                    cx.listener(move |tab_bar, _, _, cx| tab_bar.change_workspace(cx, unfold)),
                )
                .child(row.pane_count.to_string())
                .child(chevron(lists_panes))
                .into_any_element(),
        )
    }

    fn rename_tab(&mut self, tab: TabId, place: InWindow<'_, '_, Self>) {
        self.start_renaming(RenamedItem::Tab(tab), place);
    }

    fn show_tab(&self, tab: TabId, cx: &mut Context<Self>) {
        self.update_application(cx, |application, cx| application.show_tab(tab, cx));
    }

    fn pane_row(&mut self, row: &PaneRow, cx: &mut Context<Self>) -> AnyElement {
        let colours = self.colours(cx);
        let id = row.id;
        let focus = self.focus_of(RowId::Pane(id), cx);
        let open_menu = self.opens_menu(MenuKind::Pane(id));
        let title = TitleLine {
            pane: id,
            place: TitleLinePlace::TabBar,
            title: row.title.clone(),
            project: row.project.clone(),
            branch: None,
        };
        div()
            .id(ElementId::NamedInteger("pane-row".into(), id.number()))
            .track_focus(&focus)
            .role(Role::Button)
            .aria_label(row.accessible_name())
            .aria_selected(row.is_focused)
            .debug_selector(move || format!("pane-row-{}", id.number()))
            .flex()
            .items_center()
            .gap(sized(MARK_GAP))
            .h(sized(PANE_ROW_HEIGHT))
            .pl(sized(PANE_ROW_INDENT))
            .pr(sized(ROW_PADDING))
            .rounded(sized(CORNER))
            .when(row.is_focused, |line| {
                line.font_weight(FontWeight::SEMIBOLD)
            })
            .reacts_to_clicks(ClickLook::row(&colours))
            .focus_outline(&colours)
            .on_mouse_down(MouseButton::Right, move |event: &MouseDownEvent, _, cx| {
                open_menu(event.position, cx);
            })
            .on_click(cx.listener(move |tab_bar, _, _, cx| {
                tab_bar.update_application(cx, |application, cx| application.focus_pane(id, cx));
            }))
            .child(row.mark.drawn(&colours).size(sized(SMALL_MARK_SIZE)))
            .child(title.drawn(&colours))
            .child(
                small_text(&row.time, &colours)
                    .debug_selector(move || format!("row-time-{}", id.number())),
            )
            .into_any_element()
    }
}

fn shown_line(colours: &WindowColours) -> Div {
    div()
        .absolute()
        .left_0()
        .top(sized(SHOWN_LINE_INSET))
        .bottom(sized(SHOWN_LINE_INSET))
        .w(sized(SHOWN_LINE_WIDTH))
        .rounded_full()
        .bg(colours.accent)
}

fn small_text(text: &str, colours: &WindowColours) -> Div {
    div()
        .flex_none()
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colours.quiet)
        .child(text.to_owned())
}

fn tab_picture(row: &TabRow, shows_mark: bool, colours: &WindowColours) -> Div {
    let picture = match &row.picture {
        TabPicture::Icon(icon) => tab_icon(*icon)
            .size(sized(ICON_SIZE))
            .text_color(colours.quiet)
            .into_any_element(),
        TabPicture::Agent(agent) => agent_mark(agent, ICON_FRAME, colours).into_any_element(),
    };
    let shows_badge = shows_mark && row.is_busy();
    div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(sized(ICON_FRAME))
        .child(picture)
        .when(shows_badge, |frame| frame.child(badge(row.mark, colours)))
}

fn badge(mark: Mark, colours: &WindowColours) -> Div {
    div()
        .absolute()
        .bottom(sized(BADGE_OFFSET))
        .right(sized(BADGE_OFFSET))
        .p(sized(SHOWN_LINE_WIDTH))
        .rounded_full()
        .bg(colours.tab_bar)
        .child(mark.drawn(colours).size(sized(MARK_SIZE)))
}

fn second_line(row: &TabRow, colours: &WindowColours) -> Div {
    let mark = row
        .is_busy()
        .then(|| row.mark.drawn(colours).size(sized(SMALL_MARK_SIZE)));
    div()
        .flex()
        .items_center()
        .gap(sized(MARK_GAP))
        .min_w_0()
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colours.status_text(row.mark.status))
        .children(mark)
        .child(div().min_w_0().truncate().child(row.subtitle.clone()))
}

struct MarksAtTheEnd<'row> {
    status: Option<Mark>,
    agents: &'row [Arc<AgentDescription>],
}

impl MarksAtTheEnd<'_> {
    const fn is_empty(&self) -> bool {
        self.status.is_none() && self.agents.is_empty()
    }

    fn drawn(&self, colours: &WindowColours) -> Div {
        let status = self
            .status
            .map(|mark| mark.drawn(colours).size(sized(MARK_SIZE)));
        let agents = self
            .agents
            .iter()
            .map(|agent| agent_mark(agent, AGENT_BESIDE_SIZE, colours));
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(sized(GAP_BETWEEN_MARKS))
            .children(status)
            .children(agents)
    }
}
