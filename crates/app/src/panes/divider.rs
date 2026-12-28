use gpui::{
    App, AppContext as _, ClickEvent, Context, CursorStyle, Div, DragMoveEvent, ElementId,
    InteractiveElement as _, KeyDownEvent, MouseButton, ParentElement as _, Pixels, Role, Stateful,
    StatefulInteractiveElement as _, Styled as _, accesskit::Orientation, div, px, relative,
};
use omegaterm_engine::contract::layout::SplitDirection;
use omegaterm_engine::workspace::panes::Divider;
use omegaterm_engine::workspace::split_tree::Side;

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::tab_bar::dragging::NothingToShow;
use crate::window::controls::FocusOutline as _;

use super::shown_tab::Drawing;
use super::split_view::SplitView;

pub const DIVIDER_WIDTH: f32 = 1.0;
pub const GRAB_MARGIN: f32 = 5.0;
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

    pub fn move_to_pointer(
        &self,
        event: &DragMoveEvent<DraggedDivider>,
        cx: &App,
    ) -> Option<DividerMove> {
        let is_dragged = event.drag(cx).0.divider == self.divider;
        is_dragged.then(|| self.moved_to(self.share_at(event)))
    }

    fn share_at(&self, event: &DragMoveEvent<DraggedDivider>) -> f64 {
        let position = event.event.position - event.bounds.origin;
        let share = match self.direction {
            SplitDirection::SideBySide => position.x / event.bounds.size.width,
            SplitDirection::Stacked => position.y / event.bounds.size.height,
        };
        f64::from(share)
    }

    fn moved_to(&self, first_share: f64) -> DividerMove {
        DividerMove {
            divider: self.divider.clone(),
            first_share,
        }
    }

    fn moved_by_key(&self, event: &KeyDownEvent) -> Option<DividerMove> {
        self.step_for_key(&event.keystroke.key)
            .map(|step| self.moved_to(self.first_share + step))
    }

    fn moved_by_click(&self, event: &ClickEvent) -> Option<DividerMove> {
        (event.click_count() == 2).then(|| self.moved_to(EQUAL_SHARE))
    }
}

pub struct DividerMove {
    divider: Divider,
    first_share: f64,
}

impl SplitView {
    pub(super) fn move_divider(&self, wanted: &DividerMove, cx: &mut Context<Self>) {
        self.application.update(cx, |application, cx| {
            application.change_with(
                |workspace| workspace.with_divider_at(&wanted.divider, wanted.first_share),
                cx,
            );
        });
    }

    fn move_divider_if(&self, wanted: Option<DividerMove>, cx: &mut Context<Self>) {
        if let Some(wanted) = wanted {
            self.move_divider(&wanted, cx);
        }
    }
}

impl Drawing<'_, '_> {
    pub fn divider_line(&self, direction: SplitDirection) -> Div {
        let line = div().flex_none().bg(self.colours().see_through.divider);
        match direction {
            SplitDirection::SideBySide => line.w(px(DIVIDER_WIDTH)).h_full(),
            SplitDirection::Stacked => line.h(px(DIVIDER_WIDTH)).w_full(),
        }
    }

    pub fn divider_handle(&self, placed: &PlacedDivider) -> Div {
        let after_first_side = relative(Pixels::from(placed.first_share).as_f32());
        let handle = div().absolute().child(self.grab_area(placed));
        match placed.direction {
            SplitDirection::SideBySide => {
                handle.left(after_first_side).w(px(DIVIDER_WIDTH)).h_full()
            }
            SplitDirection::Stacked => handle.top(after_first_side).h(px(DIVIDER_WIDTH)).w_full(),
        }
    }

    fn grab_area(&self, placed: &PlacedDivider) -> Stateful<Div> {
        let by_mouse = placed.clone();
        let by_key = placed.clone();
        let name = placed.name();
        let selector = name.clone();
        let area = div()
            .id(ElementId::Name(name.clone().into()))
            .group(name.clone())
            .debug_selector(move || selector.clone())
            .absolute()
            .focusable()
            .tab_stop(true)
            .role(Role::Splitter)
            .aria_label("Resize panes")
            .aria_numeric_value((placed.first_share * FULL_PERCENTAGE).round())
            .aria_min_numeric_value(0.0)
            .aria_max_numeric_value(FULL_PERCENTAGE)
            .focus_outline(&self.colours())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_drag(DraggedDivider(placed.clone()), |_, _, _, cx| {
                cx.new(|_| NothingToShow)
            })
            .on_click(self.cx.listener(move |view, event, _, cx| {
                view.move_divider_if(by_mouse.moved_by_click(event), cx);
            }))
            .on_key_down(self.cx.listener(move |view, event, _, cx| {
                view.move_divider_if(by_key.moved_by_key(event), cx);
            }));
        let line = pointed_line(name, &self.colours());
        placed_over_line(area, placed.direction).child(line_inside(line, placed.direction))
    }
}

fn pointed_line(group: String, colours: &WindowColours) -> Stateful<Div> {
    let accent = colours.accent;
    let ink = colours.ink;
    div()
        .id("pointed-line")
        .absolute()
        .group_hover(group.clone(), move |style| style.bg(accent))
        .group_active(group, move |style| style.bg(ink))
}

fn placed_over_line(area: Stateful<Div>, direction: SplitDirection) -> Stateful<Div> {
    match direction {
        SplitDirection::SideBySide => area
            .aria_orientation(Orientation::Vertical)
            .cursor(CursorStyle::ResizeColumn)
            .top_0()
            .bottom_0()
            .left(sized(-GRAB_MARGIN))
            .right(sized(-GRAB_MARGIN)),
        SplitDirection::Stacked => area
            .aria_orientation(Orientation::Horizontal)
            .cursor(CursorStyle::ResizeRow)
            .left_0()
            .right_0()
            .top(sized(-GRAB_MARGIN))
            .bottom(sized(-GRAB_MARGIN)),
    }
}

fn line_inside(line: Stateful<Div>, direction: SplitDirection) -> Stateful<Div> {
    match direction {
        SplitDirection::SideBySide => line
            .top_0()
            .bottom_0()
            .left(sized(GRAB_MARGIN))
            .w(px(DIVIDER_WIDTH)),
        SplitDirection::Stacked => line
            .left_0()
            .right_0()
            .top(sized(GRAB_MARGIN))
            .h(px(DIVIDER_WIDTH)),
    }
}
