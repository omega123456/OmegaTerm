use std::sync::Arc;

use gpui::{
    AnyElement, ClickEvent, Context, Div, ElementId, FontWeight, InteractiveElement as _,
    IntoElement as _, MouseButton, MouseDownEvent, ParentElement as _, Role, Stateful,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _,
};
use omegaterm_engine::contract::agents::AgentDescription;
use omegaterm_engine::contract::identifiers::TabId;
use omegaterm_engine::contract::settings::TabRows;
use omegaterm_engine::workspace::state::Workspace;

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::events::{MenuKind, RenamedItem};
use crate::window::click_look::{ClickLook, ReactsToClicks as _};
use crate::window::controls::{
    FocusOutline as _, KeepsPressFromRow as _, SMALL_TEXT_SIZE, ToolName, chevron, tool_frame,
};
use crate::window::in_window::InWindow;
use crate::window::marks::{Mark, agent_mark, branch_mark};
use crate::window::picture::{Picture, PicturePlace};
use crate::window::shown_line::shown_line;
use crate::window::title_line::{TitleLine, TitleLinePlace};
use crate::window::whole_name::{name_told_whole_when_cut, with_tooltip};

use super::dragging::{DraggedTab, marked_as_drop_place, preview_named};
use super::row_line::RowLine;
use super::rows::{PaneRow, RowId, TabRow};
use super::{CORNER, DOUBLE_CLICK, TabBar};

const TWO_LINE_HEIGHT: f32 = 44.0;
const ONE_LINE_HEIGHT: f32 = 32.0;
const PANE_ROW_HEIGHT: f32 = 28.0;
const PANE_ROW_INDENT: f32 = 42.0;
const PANE_ROWS_GAP: f32 = 4.0;
const ROW_PADDING: f32 = 8.0;
const ICON_GAP: f32 = 10.0;
const ICON_FRAME: f32 = 24.0;
const AGENT_BESIDE_SIZE: f32 = 14.0;
const AGENT_BESIDE_GAP: f32 = 6.0;
const MARK_GAP: f32 = 6.0;
const SMALL_MARK_SIZE: f32 = 12.0;
const MARK_SIZE: f32 = 14.0;
const UNFOLD_WIDTH: f32 = 36.0;
const NARROWEST_WITH_AGENTS_BESIDE: f64 = 220.0;
const BADGE_PADDING: f32 = 2.0;
const USUAL_BADGE: BadgeLook = BadgeLook {
    size: MARK_SIZE,
    right: -5.0,
    bottom: -5.0,
};
const BADGE_BESIDE_LETTERS: BadgeLook = BadgeLook {
    size: SMALL_MARK_SIZE,
    right: -10.0,
    bottom: -10.0,
};
const BADGE_BESIDE_LETTERS_IN_ONE_LINE: BadgeLook = BadgeLook {
    bottom: -6.0,
    ..BADGE_BESIDE_LETTERS
};

struct BadgeLook {
    size: f32,
    right: f32,
    bottom: f32,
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
        let shows_pane_rows = !is_icon_only && !pane_rows.is_empty();
        let has_status = self.status_at_the_end(row, cx).is_some();
        let unfold = self.unfold_button(row, cx);
        let shows_buttons = self.shows_row_buttons(RenamedItem::Tab(id), cx);
        let frame = RowLine {
            row: RowId::Tab(id),
            name: row.name.clone(),
            shows_buttons,
            has_something_at_the_end: has_status || unfold.is_some(),
        };
        let line = self
            .row_line(&frame, cx)
            .when(row.is_shown, |line| {
                line.bg(colours.raised).child(shown_line(colours.accent))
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
        let has_one_line = self.has_one_line(cx);
        let height = match has_one_line {
            true => ONE_LINE_HEIGHT,
            false => TWO_LINE_HEIGHT,
        };
        let id = row.id;
        let focus = self.focus_of(RowId::Tab(id), cx);
        let text = self.tab_text(row, cx);
        let status = self
            .status_at_the_end(row, cx)
            .map(|mark| mark.drawn(&colours).size(sized(MARK_SIZE)));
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
            .child(self.tab_picture(row, cx))
            .when(!is_icon_only, |main| main.child(text).children(status))
    }

    fn has_one_line(&self, cx: &Context<Self>) -> bool {
        self.application.read(cx).settings().look.tab_rows == TabRows::OneLine
    }

    fn status_at_the_end(&self, row: &TabRow, cx: &Context<Self>) -> Option<Mark> {
        let shows_status = self.has_one_line(cx) && row.is_busy();
        shows_status.then_some(row.mark)
    }

    fn agents_beside_the_name<'row>(
        &self,
        row: &'row TabRow,
        cx: &Context<Self>,
    ) -> &'row [Arc<AgentDescription>] {
        let workspace = self.application.read(cx).workspace();
        let has_room = workspace.layout().tab_bar.width >= NARROWEST_WITH_AGENTS_BESIDE;
        match has_room {
            true => &row.agents_beside,
            false => &[],
        }
    }

    fn tab_picture(&self, row: &TabRow, cx: &Context<Self>) -> Stateful<Div> {
        let colours = self.colours(cx);
        let is_icon_only = self.is_icon_only(cx);
        let tab = row.id;
        let place = match is_icon_only {
            true => PicturePlace::IconOnlyTab,
            false => PicturePlace::Tab,
        };
        let tooltip = match is_icon_only {
            true => row.name_with_place(),
            false => row.place_beside_the_name(),
        };
        let shows_badge = is_icon_only && row.is_busy();
        let badge_look = badge_look(&row.picture, self.has_one_line(cx));
        let frame = div()
            .id(ElementId::NamedInteger("tab-picture".into(), tab.number()))
            .debug_selector(move || format!("tab-picture-{}", tab.number()))
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(sized(ICON_FRAME))
            .child(row.picture.drawn(place, &colours))
            .when(shows_badge, |frame| {
                frame.child(badge_look.drawn(row.mark, &colours))
            });
        with_tooltip(frame, tooltip)
    }

    fn tab_text(&self, row: &TabRow, cx: &mut Context<Self>) -> AnyElement {
        let colours = self.colours(cx);
        let has_one_line = self.has_one_line(cx);
        let tab = row.id;
        let name = self
            .name_field(RenamedItem::Tab(tab), cx)
            .unwrap_or_else(|| {
                name_told_whole_when_cut(row.name.clone())
                    .debug_selector(move || format!("tab-name-{}", tab.number()))
                    .font_weight(FontWeight::MEDIUM)
                    .into_any_element()
            });
        let agents = self.agents_beside_the_name(row, cx).iter().map(|agent| {
            let selector = format!("agent-beside-{}", agent.id.0);
            agent_mark(agent, AGENT_BESIDE_SIZE, &colours).debug_selector(move || selector)
        });
        let branch_mark = row.worktree.as_ref().map(|_| {
            branch_mark(&colours).debug_selector(move || format!("tab-branch-{}", tab.number()))
        });
        let first_line = div()
            .flex()
            .items_center()
            .gap(sized(AGENT_BESIDE_GAP))
            .min_w_0()
            .children(branch_mark)
            .child(name)
            .children(agents);
        div()
            .flex()
            .flex_1()
            .flex_col()
            .min_w_0()
            .child(first_line)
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
            text: row.text.clone(),
        };
        let picture = row.picture.as_ref().map(|picture| {
            let slot = picture
                .in_pane_slot(&colours)
                .id(ElementId::NamedInteger("row-picture".into(), id.number()))
                .debug_selector(move || format!("row-picture-{}", id.number()));
            with_tooltip(slot, row.whereabouts.full_name())
        });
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
                line.relative()
                    .bg(colours.raised)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(shown_line(colours.accent))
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
            .children(picture)
            .child(title.drawn(&colours))
            .child(
                small_text(&row.time, &colours)
                    .debug_selector(move || format!("row-time-{}", id.number())),
            )
            .into_any_element()
    }
}

fn small_text(text: &str, colours: &WindowColours) -> Div {
    div()
        .flex_none()
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colours.quiet)
        .child(text.to_owned())
}

const fn badge_look(picture: &Picture, has_one_line: bool) -> BadgeLook {
    if !picture.has_letters() {
        return USUAL_BADGE;
    }
    match has_one_line {
        true => BADGE_BESIDE_LETTERS_IN_ONE_LINE,
        false => BADGE_BESIDE_LETTERS,
    }
}

impl BadgeLook {
    fn drawn(&self, mark: Mark, colours: &WindowColours) -> Div {
        div()
            .absolute()
            .bottom(sized(self.bottom))
            .right(sized(self.right))
            .p(sized(BADGE_PADDING))
            .rounded_full()
            .bg(colours.tab_bar)
            .child(mark.drawn(colours).size(sized(self.size)))
    }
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
