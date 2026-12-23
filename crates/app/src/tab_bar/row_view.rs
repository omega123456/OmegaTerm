use gpui::{
    AnyElement, ClickEvent, Context, Div, ElementId, FontWeight, InteractiveElement as _,
    IntoElement as _, MouseButton, MouseDownEvent, ParentElement as _, Role, Stateful,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px,
};
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::identifiers::TabId;
use omegaterm_engine::contract::settings::TabRows;
use omegaterm_engine::workspace::state::Workspace;

use crate::appearance::WindowColours;
use crate::application::events::{MenuKind, RenamedItem};
use crate::icons::{ControlIcon, tab_icon};
use crate::window::controls::{
    FocusOutline as _, KeepsPressFromRow as _, SMALL_TEXT_SIZE, TOOL_SIZE, ToolLook, ToolName,
    chevron, tool_button, tool_frame,
};
use crate::window::in_window::InWindow;
use crate::window::marks::{Mark, agent_mark};

use super::dragging::{DraggedTab, marked_as_drop_place, preview_named};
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
const MORE_BUTTON_EDGE: f32 = 4.0;
const ROOM_FOR_MORE_BUTTON: f32 = MORE_BUTTON_EDGE + TOOL_SIZE;
const BADGE_OFFSET: f32 = -5.0;
const ROW_GROUP: &str = "row";

pub(super) struct MoreButton {
    pub id: ElementId,
    pub row_name: String,
    pub kind: MenuKind,
}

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
        let open_menu = self.opens_menu(MenuKind::Tab(id));
        let shows_pane_rows = !is_icon_only && !pane_rows.is_empty();
        let more = MoreButton {
            id: ElementId::NamedInteger("tab-more".into(), id.number()),
            row_name: row.name.clone(),
            kind: MenuKind::Tab(id),
        };
        let line = div()
            .id(ElementId::NamedInteger("tab".into(), id.number()))
            .group(ROW_GROUP)
            .relative()
            .flex()
            .items_center()
            .rounded(px(CORNER))
            .hover(|style| style.bg(colours.hover))
            .when(row.is_shown, |line| {
                line.bg(colours.raised).child(shown_line(&colours))
            })
            .on_mouse_down(MouseButton::Right, move |event: &MouseDownEvent, _, cx| {
                open_menu(event.position, cx);
            })
            .on_drag(DraggedTab(id), preview_named(row.name.clone(), colours))
            .drag_over::<DraggedTab>(move |style, _, _, _| marked_as_drop_place(style, &colours))
            .on_drop(cx.listener(move |tab_bar, dragged: &DraggedTab, _, cx| {
                let moved = dragged.0;
                tab_bar.change_workspace(cx, |workspace| workspace.with_tab_before(moved, id));
            }))
            .child(self.tab_main(row, cx))
            .when(!is_icon_only, |line| {
                line.children(self.unfold_button(row, cx))
                    .child(self.more_button(more, cx))
            });
        div()
            .child(line)
            .when(shows_pane_rows, |tab| {
                tab.child(div().mb(px(PANE_ROWS_GAP)).children(pane_rows))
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
        div()
            .id(ElementId::NamedInteger("tab-main".into(), id.number()))
            .track_focus(&focus)
            .role(Role::Tab)
            .aria_label(row.accessible_name())
            .aria_selected(row.is_shown)
            .debug_selector(move || format!("tab-{}", id.number()))
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(ICON_GAP))
            .h(px(height))
            .px(px(ROW_PADDING))
            .rounded(px(CORNER))
            .when(is_icon_only, |main| main.justify_center().px_0())
            .focus_outline(&colours)
            .on_click(cx.listener(move |tab_bar, event: &ClickEvent, window, cx| {
                match event.click_count() {
                    DOUBLE_CLICK => tab_bar.rename_tab(id, InWindow { window, cx }),
                    _ => tab_bar.show_tab(id, cx),
                }
            }))
            .child(tab_picture(row, is_icon_only, &colours))
            .when(!is_icon_only, |main| {
                main.child(text)
                    .children(marks_at_the_end(row, has_one_line, &colours))
            })
    }

    fn tab_text(&self, row: &TabRow, cx: &mut Context<Self>) -> AnyElement {
        let colours = self.colours(cx);
        let has_one_line = self.application.read(cx).settings().look.tab_rows == TabRows::OneLine;
        let name = self
            .name_field(RenamedItem::Tab(row.id), cx)
            .unwrap_or_else(|| {
                div()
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
        if row.pane_count == 1 {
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
                .w(px(UNFOLD_WIDTH))
                .text_size(px(SMALL_TEXT_SIZE))
                .group_hover(ROW_GROUP, |style| style.mr(px(ROOM_FOR_MORE_BUTTON)))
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

    pub(super) fn more_button(&self, more: MoreButton, cx: &Context<Self>) -> AnyElement {
        let colours = self.colours(cx);
        let open_menu = self.opens_menu(more.kind);
        let look = ToolLook {
            id: more.id,
            icon: ControlIcon::More,
            label: format!("More for {}", more.row_name).into(),
        };
        tool_button(look, &colours)
            .absolute()
            .right(px(MORE_BUTTON_EDGE))
            .bg(colours.raised)
            .opacity(0.0)
            .group_hover(ROW_GROUP, |style| style.opacity(1.0))
            .focus(|style| style.opacity(1.0))
            .keeps_press_from_row()
            .on_click(move |event, _, cx| open_menu(event.position(), cx))
            .into_any_element()
    }

    fn pane_row(&mut self, row: &PaneRow, cx: &mut Context<Self>) -> AnyElement {
        let colours = self.colours(cx);
        let id = row.id;
        let focus = self.focus_of(RowId::Pane(id), cx);
        let open_menu = self.opens_menu(MenuKind::Pane(id));
        let name = format!("{}, {}", row.title, row.mark.status.label());
        div()
            .id(ElementId::NamedInteger("pane-row".into(), id.number()))
            .track_focus(&focus)
            .role(Role::Button)
            .aria_label(name)
            .aria_selected(row.is_focused)
            .debug_selector(move || format!("pane-row-{}", id.number()))
            .flex()
            .items_center()
            .gap(px(MARK_GAP))
            .h(px(PANE_ROW_HEIGHT))
            .pl(px(PANE_ROW_INDENT))
            .pr(px(ROW_PADDING))
            .rounded(px(CORNER))
            .when(row.is_focused, |line| {
                line.font_weight(FontWeight::SEMIBOLD)
            })
            .hover(|style| style.bg(colours.hover))
            .focus_outline(&colours)
            .on_mouse_down(MouseButton::Right, move |event: &MouseDownEvent, _, cx| {
                open_menu(event.position, cx);
            })
            .on_click(cx.listener(move |tab_bar, _, _, cx| {
                tab_bar.update_application(cx, |application, cx| application.focus_pane(id, cx));
            }))
            .child(row.mark.drawn(&colours).size(px(SMALL_MARK_SIZE)))
            .child(div().flex_1().min_w_0().truncate().child(row.title.clone()))
            .child(small_text(&row.time, &colours))
            .into_any_element()
    }
}

fn shown_line(colours: &WindowColours) -> Div {
    div()
        .absolute()
        .left_0()
        .top(px(SHOWN_LINE_INSET))
        .bottom(px(SHOWN_LINE_INSET))
        .w(px(SHOWN_LINE_WIDTH))
        .rounded_full()
        .bg(colours.accent)
}

fn small_text(text: &str, colours: &WindowColours) -> Div {
    div()
        .flex_none()
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(colours.quiet)
        .child(text.to_owned())
}

fn tab_picture(row: &TabRow, shows_mark: bool, colours: &WindowColours) -> Div {
    let picture = match &row.picture {
        TabPicture::Icon(icon) => tab_icon(*icon)
            .size(px(ICON_SIZE))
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
        .size(px(ICON_FRAME))
        .child(picture)
        .when(shows_badge, |frame| frame.child(badge(row.mark, colours)))
}

fn badge(mark: Mark, colours: &WindowColours) -> Div {
    div()
        .absolute()
        .bottom(px(BADGE_OFFSET))
        .right(px(BADGE_OFFSET))
        .p(px(SHOWN_LINE_WIDTH))
        .rounded_full()
        .bg(colours.tab_bar)
        .child(mark.drawn(colours).size(px(MARK_SIZE)))
}

fn second_line(row: &TabRow, colours: &WindowColours) -> Div {
    let mark = row
        .is_busy()
        .then(|| row.mark.drawn(colours).size(px(SMALL_MARK_SIZE)));
    div()
        .flex()
        .items_center()
        .gap(px(MARK_GAP))
        .min_w_0()
        .text_size(px(SMALL_TEXT_SIZE))
        .text_color(colours.status_text(row.mark.status))
        .children(mark)
        .child(div().min_w_0().truncate().child(row.subtitle.clone()))
}

fn marks_at_the_end(row: &TabRow, has_one_line: bool, colours: &WindowColours) -> Option<Div> {
    let shows_status = has_one_line && row.mark.status != AgentStatus::Idle;
    if !shows_status && row.agents_beside.is_empty() {
        return None;
    }
    let agents = row
        .agents_beside
        .iter()
        .map(|agent| agent_mark(agent, AGENT_BESIDE_SIZE, colours));
    Some(
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(MORE_BUTTON_EDGE))
            .when(shows_status, |marks| {
                marks.child(row.mark.drawn(colours).size(px(MARK_SIZE)))
            })
            .children(agents),
    )
}
