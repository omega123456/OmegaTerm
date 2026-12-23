use gpui::{
    AnyElement, ClickEvent, Context, ElementId, FontWeight, InteractiveElement as _,
    IntoElement as _, MouseButton, MouseDownEvent, ParentElement as _, Role, Stateful,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px,
};
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::identifiers::GroupId;

use crate::application::events::{MenuKind, RenamedItem};
use crate::window::controls::{FocusOutline as _, SMALL_TEXT_SIZE, chevron};
use crate::window::in_window::InWindow;
use crate::window::marks::Mark;

use super::dragging::{DraggedGroup, DraggedTab, marked_as_drop_place, preview_named};
use super::row_view::MoreButton;
use super::rows::{GroupRow, RowId};
use super::{CORNER, DOUBLE_CLICK, EMPTY_TEXT_PADDING, MARK_SIZE, TabBar};

const GROUP_HEIGHT: f32 = 28.0;
const GROUP_GAP: f32 = 8.0;
const PART_GAP: f32 = 6.0;
const SIDE_PADDING: f32 = 4.0;
const DOT_SIZE: f32 = 10.0;
const TABS_INDENT: f32 = 8.0;
const TABS_PADDING: f32 = 6.0;
const NARROW_TABS_PADDING: f32 = 2.0;
const ROW_GROUP: &str = "row";

#[derive(Clone, Copy)]
struct RowFold {
    group: GroupId,
    is_unfolded: bool,
}

impl TabBar {
    pub(super) fn group(&mut self, row: &GroupRow, cx: &mut Context<Self>) -> AnyElement {
        let colours = self.colours(cx);
        let id = row.id;
        let tabs = row.is_unfolded.then(|| self.group_tabs(row, cx));
        div()
            .id(ElementId::NamedInteger("group".into(), id.number()))
            .mb(px(GROUP_GAP))
            .rounded(px(CORNER))
            .drag_over::<DraggedTab>(move |style, _, _, _| marked_as_drop_place(style, &colours))
            .drag_over::<DraggedGroup>(move |style, _, _, _| marked_as_drop_place(style, &colours))
            .on_drop(cx.listener(move |tab_bar, dragged: &DraggedTab, _, cx| {
                let moved = dragged.0;
                tab_bar
                    .change_workspace(cx, |workspace| workspace.with_tab_in_group(moved, Some(id)));
            }))
            .on_drop(cx.listener(move |tab_bar, dragged: &DraggedGroup, _, cx| {
                let moved = dragged.0;
                tab_bar.change_workspace(cx, |workspace| workspace.with_group_before(moved, id));
            }))
            .child(self.group_head(row, cx))
            .children(tabs)
            .into_any_element()
    }

    fn group_tabs(&mut self, row: &GroupRow, cx: &mut Context<Self>) -> AnyElement {
        let colours = self.colours(cx);
        let is_icon_only = self.is_icon_only(cx);
        let tabs: Vec<AnyElement> = row.tabs.iter().map(|tab| self.tab(tab, cx)).collect();
        let shows_hint = row.tab_count == 0 && !is_icon_only;
        let hint = shows_hint.then(|| {
            div()
                .p(px(EMPTY_TEXT_PADDING))
                .text_color(colours.quiet)
                .child("Drop tabs here")
        });
        div()
            .ml(px(TABS_INDENT))
            .pl(px(TABS_PADDING))
            .border_l_2()
            .border_color(colours.group_mark(row.colour))
            .when(is_icon_only, |tabs| tabs.ml_0().pl(px(NARROW_TABS_PADDING)))
            .children(tabs)
            .children(hint)
            .into_any_element()
    }

    fn group_head(&mut self, row: &GroupRow, cx: &mut Context<Self>) -> AnyElement {
        let colours = self.colours(cx);
        let is_icon_only = self.is_icon_only(cx);
        let id = row.id;
        let open_menu = self.opens_menu(MenuKind::Group(id));
        let more = MoreButton {
            id: ElementId::NamedInteger("group-more".into(), id.number()),
            row_name: row.name.clone(),
            kind: MenuKind::Group(id),
        };
        div()
            .id(ElementId::NamedInteger("group-head".into(), id.number()))
            .group(ROW_GROUP)
            .relative()
            .flex()
            .items_center()
            .rounded(px(CORNER))
            .hover(|style| style.bg(colours.hover))
            .on_mouse_down(MouseButton::Right, move |event: &MouseDownEvent, _, cx| {
                open_menu(event.position, cx);
            })
            .on_drag(DraggedGroup(id), preview_named(row.name.clone(), colours))
            .child(self.group_main(row, cx))
            .when(!is_icon_only, |head| head.child(self.more_button(more, cx)))
            .into_any_element()
    }

    fn group_main(&mut self, row: &GroupRow, cx: &mut Context<Self>) -> Stateful<gpui::Div> {
        let colours = self.colours(cx);
        let is_icon_only = self.is_icon_only(cx);
        let id = row.id;
        let is_unfolded = row.is_unfolded;
        let row_fold = RowFold {
            group: id,
            is_unfolded,
        };
        let focus = self.focus_of(RowId::Group(id), cx);
        let dot = div()
            .flex_none()
            .size(px(DOT_SIZE))
            .rounded_full()
            .bg(colours.group_mark(row.colour));
        let rolled_up = row.rolled_up.map(|status| self.rolled_up(status, cx));
        let name = self.group_name(row, cx);
        div()
            .id(ElementId::NamedInteger("group-main".into(), id.number()))
            .track_focus(&focus)
            .role(Role::Button)
            .aria_label(accessible_name(row))
            .aria_expanded(is_unfolded)
            .debug_selector(move || format!("group-{}", id.number()))
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(PART_GAP))
            .h(px(GROUP_HEIGHT))
            .px(px(SIDE_PADDING))
            .rounded(px(CORNER))
            .when(is_icon_only, |main| main.justify_center().px_0())
            .focus_outline(&colours)
            .on_click(cx.listener(move |tab_bar, event: &ClickEvent, window, cx| {
                match event.click_count() {
                    DOUBLE_CLICK => tab_bar.rename_group(row_fold, InWindow { window, cx }),
                    _ => tab_bar.switch_fold(row_fold, cx),
                }
            }))
            .when(!is_icon_only, |main| {
                main.child(div().text_color(colours.quiet).child(chevron(is_unfolded)))
            })
            .child(dot)
            .when(!is_icon_only, |main| main.child(name))
            .children(rolled_up)
    }

    fn switch_fold(&self, row: RowFold, cx: &mut Context<Self>) {
        self.change_workspace(cx, |workspace| {
            workspace.with_group_folded(row.group, row.is_unfolded)
        });
    }

    fn rename_group(&mut self, row: RowFold, place: InWindow<'_, '_, Self>) {
        self.switch_fold(row, place.cx);
        self.start_renaming(RenamedItem::Group(row.group), place);
    }

    fn group_name(&self, row: &GroupRow, cx: &mut Context<Self>) -> AnyElement {
        let colours = self.colours(cx);
        if let Some(field) = self.name_field(RenamedItem::Group(row.id), cx) {
            return field;
        }
        div()
            .flex()
            .min_w_0()
            .items_center()
            .gap(px(PART_GAP))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(row.name.clone()),
            )
            .child(
                div()
                    .text_size(px(SMALL_TEXT_SIZE))
                    .text_color(colours.quiet)
                    .child(row.tab_count.to_string()),
            )
            .into_any_element()
    }

    fn rolled_up(&self, status: AgentStatus, cx: &Context<Self>) -> AnyElement {
        let colours = self.colours(cx);
        let is_icon_only = self.is_icon_only(cx);
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(SIDE_PADDING))
            .when(!is_icon_only, |rolled_up| rolled_up.ml_auto())
            .text_size(px(SMALL_TEXT_SIZE))
            .text_color(colours.status_text(status))
            .child(Mark::plain(status).drawn(&colours).size(px(MARK_SIZE)))
            .when(!is_icon_only, |rolled_up| rolled_up.child(status.label()))
            .into_any_element()
    }
}

fn accessible_name(row: &GroupRow) -> String {
    let tabs = match row.tab_count {
        1 => "1 tab".to_owned(),
        count => format!("{count} tabs"),
    };
    let status = row
        .rolled_up
        .map(|status| format!(", {}", status.label()))
        .unwrap_or_default();
    format!("{}, {tabs}{status}", row.name)
}
