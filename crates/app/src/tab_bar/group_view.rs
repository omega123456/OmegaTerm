use gpui::{
    AnyElement, AppContext as _, Context, ElementId, FontWeight, InteractiveElement as _,
    IntoElement as _, MouseButton, MouseDownEvent, ParentElement as _, Role, Stateful,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
    rgb,
};
use omegaterm_engine::contract::agents::AgentStatus;

use crate::application::events::{MenuKind, RenamedItem};
use crate::icons::ControlIcon;
use crate::window::controls::{FocusOutline as _, SMALL_TEXT_SIZE, ToolLook, chevron};
use crate::window::marks::Mark;

use super::dragging::{DragPreview, DraggedGroup, DraggedTab, marked_as_drop_place};
use super::rows::{GroupRow, RowId};
use super::{CORNER, EMPTY_TEXT_PADDING, MARK_SIZE, TabBar};

const GROUP_HEIGHT: f32 = 28.0;
const GROUP_GAP: f32 = 8.0;
const PART_GAP: f32 = 6.0;
const SIDE_PADDING: f32 = 4.0;
const DOT_SIZE: f32 = 10.0;
const TABS_INDENT: f32 = 8.0;
const TABS_PADDING: f32 = 6.0;
const NARROW_TABS_PADDING: f32 = 2.0;
const ROW_GROUP: &str = "row";

impl TabBar {
    pub(super) fn group(
        &mut self,
        row: &GroupRow,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colours = self.colours(cx);
        let id = row.id;
        let tabs = row.is_unfolded.then(|| self.group_tabs(row, window, cx));
        div()
            .id(ElementId::NamedInteger("group".into(), id.number()))
            .mb(px(GROUP_GAP))
            .rounded(px(CORNER))
            .drag_over::<DraggedTab>(move |style, _, _, _| marked_as_drop_place(style, &colours))
            .drag_over::<DraggedGroup>(move |style, _, _, _| marked_as_drop_place(style, &colours))
            .on_drop(cx.listener(move |tab_bar, dragged: &DraggedTab, _, cx| {
                let moved = dragged.0;
                tab_bar.update_application(cx, |application, cx| {
                    let next = application.workspace().with_tab_in_group(moved, Some(id));
                    application.change_workspace(next, cx);
                });
            }))
            .on_drop(cx.listener(move |tab_bar, dragged: &DraggedGroup, _, cx| {
                let moved = dragged.0;
                tab_bar.update_application(cx, |application, cx| {
                    let next = application.workspace().with_group_before(moved, id);
                    application.change_workspace(next, cx);
                });
            }))
            .child(self.group_head(row, cx))
            .children(tabs)
            .into_any_element()
    }

    fn group_tabs(
        &mut self,
        row: &GroupRow,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colours = self.colours(cx);
        let is_icon_only = self.is_icon_only(cx);
        let tabs: Vec<AnyElement> = row
            .tabs
            .iter()
            .map(|tab| self.tab(tab, window, cx))
            .collect();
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
            .border_color(rgb(row.colour.to_hex()))
            .when(is_icon_only, |tabs| tabs.ml_0().pl(px(NARROW_TABS_PADDING)))
            .children(tabs)
            .children(hint)
            .into_any_element()
    }

    fn group_head(&mut self, row: &GroupRow, cx: &mut Context<Self>) -> AnyElement {
        let colours = self.colours(cx);
        let is_icon_only = self.is_icon_only(cx);
        let id = row.id;
        let dragged_name = row.name.clone();
        let open_menu = Self::opens_menu(MenuKind::Group(id), cx);
        let more = ToolLook {
            id: ElementId::NamedInteger("group-more".into(), id.number()),
            icon: ControlIcon::More,
            label: format!("More for {}", row.name).into(),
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
            .on_drag(DraggedGroup(id), move |_, _, _, cx| {
                let name = dragged_name.clone().into();
                cx.new(|_| DragPreview { name, colours })
            })
            .child(self.group_main(row, cx))
            .when(!is_icon_only, |head| {
                head.child(self.more_button(more, MenuKind::Group(id), cx))
            })
            .into_any_element()
    }

    fn group_main(&mut self, row: &GroupRow, cx: &mut Context<Self>) -> Stateful<gpui::Div> {
        let colours = self.colours(cx);
        let is_icon_only = self.is_icon_only(cx);
        let id = row.id;
        let is_unfolded = row.is_unfolded;
        let focus = self.focus_of(RowId::Group(id), cx);
        let dot = div()
            .flex_none()
            .size(px(DOT_SIZE))
            .rounded_full()
            .bg(rgb(row.colour.to_hex()));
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
            .on_click(
                cx.listener(move |tab_bar, event: &gpui::ClickEvent, window, cx| {
                    if event.click_count() == 2 {
                        tab_bar.start_renaming(RenamedItem::Group(id), window, cx);
                        return;
                    }
                    tab_bar.update_application(cx, |application, cx| {
                        let next = application.workspace().with_group_folded(id, is_unfolded);
                        application.change_workspace(next, cx);
                    });
                }),
            )
            .when(!is_icon_only, |main| {
                main.child(div().text_color(colours.quiet).child(chevron(is_unfolded)))
            })
            .child(dot)
            .when(!is_icon_only, |main| main.child(name))
            .children(rolled_up)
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
