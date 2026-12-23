use gpui::{
    AnyElement, AppContext as _, Context, CursorStyle, DragMoveEvent, ElementId,
    InteractiveElement as _, IntoElement as _, KeyDownEvent, MouseButton, ParentElement as _, Role,
    StatefulInteractiveElement as _, Styled as _, accesskit::Orientation, div, px,
};
use omegaterm_engine::contract::layout::SplitDirection;
use omegaterm_engine::workspace::panes::Divider;
use omegaterm_engine::workspace::split_tree::Side;

use crate::appearance::WindowColours;
use crate::tab_bar::dragging::NothingToShow;

use super::split_view::SplitView;

pub const DIVIDER_WIDTH: f32 = 1.0;
const GRAB_MARGIN: f32 = 5.0;
const DIVIDER_LAYER: usize = 1;
const EQUAL_SHARE: f64 = 0.5;
const KEY_STEP: f64 = 0.04;
const FULL_PERCENTAGE: f64 = 100.0;

#[derive(Clone, Debug, PartialEq)]
pub struct DraggedDivider(pub PlacedDivider);

#[derive(Clone, Debug, PartialEq)]
pub struct PlacedDivider {
    pub divider: Divider,
    pub direction: SplitDirection,
    pub first_share: f64,
}

impl PlacedDivider {
    fn has_same_place_as(&self, other: &Self) -> bool {
        self.divider == other.divider
    }

    fn name(&self) -> String {
        let path: String = self
            .divider
            .path
            .iter()
            .map(|side| match side {
                Side::First => "-first",
                Side::Second => "-second",
            })
            .collect();
        format!("divider{path}")
    }

    fn step_for_key(&self, key: &str) -> Option<f64> {
        match (self.direction, key) {
            (SplitDirection::SideBySide, "left") | (SplitDirection::Stacked, "up") => {
                Some(-KEY_STEP)
            }
            (SplitDirection::SideBySide, "right") | (SplitDirection::Stacked, "down") => {
                Some(KEY_STEP)
            }
            _ => None,
        }
    }

    fn share_at(&self, event: &DragMoveEvent<DraggedDivider>) -> f64 {
        let position = event.event.position - event.bounds.origin;
        let share = match self.direction {
            SplitDirection::SideBySide => position.x / event.bounds.size.width,
            SplitDirection::Stacked => position.y / event.bounds.size.height,
        };
        f64::from(share)
    }
}

impl SplitView {
    pub(super) fn drag_divider(
        &self,
        placed: &PlacedDivider,
        event: &DragMoveEvent<DraggedDivider>,
        cx: &mut Context<Self>,
    ) {
        let is_dragged = event.drag(cx).0.has_same_place_as(placed);
        if is_dragged {
            self.move_divider_to(&placed.divider, placed.share_at(event), cx);
        }
    }

    fn move_divider_to(&self, divider: &Divider, share: f64, cx: &mut Context<Self>) {
        self.application.update(cx, |application, cx| {
            let next = application.workspace().with_divider_at(divider, share);
            application.change_workspace(next, cx);
        });
    }

    pub(super) fn divider(
        &self,
        placed: &PlacedDivider,
        colours: &WindowColours,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let line = div().relative().flex_none().bg(colours.see_through.divider);
        let line = match placed.direction {
            SplitDirection::SideBySide => line.w(px(DIVIDER_WIDTH)).h_full(),
            SplitDirection::Stacked => line.h(px(DIVIDER_WIDTH)).w_full(),
        };
        line.child(gpui::deferred(self.grab_area(placed, colours, cx)).with_priority(DIVIDER_LAYER))
            .into_any_element()
    }

    fn grab_area(
        &self,
        placed: &PlacedDivider,
        colours: &WindowColours,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let marked = colours.accent;
        let by_mouse = placed.clone();
        let by_key = placed.clone();
        let name = placed.name();
        let selector = name.clone();
        let line = div()
            .absolute()
            .group_hover(name.clone(), move |style| style.bg(marked));
        let area = div()
            .id(ElementId::Name(name.clone().into()))
            .group(name)
            .debug_selector(move || selector.clone())
            .absolute()
            .focusable()
            .tab_stop(true)
            .role(Role::Splitter)
            .aria_label("Resize panes")
            .aria_numeric_value((placed.first_share * FULL_PERCENTAGE).round())
            .aria_min_numeric_value(0.0)
            .aria_max_numeric_value(FULL_PERCENTAGE)
            .focus_visible(move |style| style.bg(marked))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_drag(DraggedDivider(placed.clone()), |_, _, _, cx| {
                cx.new(|_| NothingToShow)
            })
            .on_click(cx.listener(move |view, event: &gpui::ClickEvent, _, cx| {
                if event.click_count() == 2 {
                    view.move_divider_to(&by_mouse.divider, EQUAL_SHARE, cx);
                }
            }))
            .on_key_down(cx.listener(move |view, event: &KeyDownEvent, _, cx| {
                if let Some(step) = by_key.step_for_key(&event.keystroke.key) {
                    view.move_divider_to(&by_key.divider, by_key.first_share + step, cx);
                }
            }));
        match placed.direction {
            SplitDirection::SideBySide => area
                .aria_orientation(Orientation::Vertical)
                .cursor(CursorStyle::ResizeColumn)
                .top_0()
                .bottom_0()
                .left(px(-GRAB_MARGIN))
                .right(px(-GRAB_MARGIN))
                .child(
                    line.top_0()
                        .bottom_0()
                        .left(px(GRAB_MARGIN))
                        .w(px(DIVIDER_WIDTH)),
                ),
            SplitDirection::Stacked => area
                .aria_orientation(Orientation::Horizontal)
                .cursor(CursorStyle::ResizeRow)
                .left_0()
                .right_0()
                .top(px(-GRAB_MARGIN))
                .bottom(px(-GRAB_MARGIN))
                .child(
                    line.left_0()
                        .right_0()
                        .top(px(GRAB_MARGIN))
                        .h(px(DIVIDER_WIDTH)),
                ),
        }
        .into_any_element()
    }
}
