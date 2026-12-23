use gpui::{
    AnyElement, Bounds, Context, DragMoveEvent, IntoElement as _, Pixels, Point, Styled as _, div,
    relative,
};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::workspace::split_tree::{Edge, Neighbour};

use crate::appearance::WindowColours;
use crate::tab_bar::dragging::DraggedPane;

use super::split_view::SplitView;

const HALF: f32 = 0.5;

struct EdgeDistance {
    edge: Edge,
    share: f32,
}

pub fn nearest_edge(bounds: Bounds<Pixels>, position: Point<Pixels>) -> Edge {
    let from_left = (position.x - bounds.left()) / bounds.size.width;
    let from_top = (position.y - bounds.top()) / bounds.size.height;
    let distances = [
        EdgeDistance {
            edge: Edge::Left,
            share: from_left,
        },
        EdgeDistance {
            edge: Edge::Right,
            share: 1.0 - from_left,
        },
        EdgeDistance {
            edge: Edge::Top,
            share: from_top,
        },
        EdgeDistance {
            edge: Edge::Bottom,
            share: 1.0 - from_top,
        },
    ];
    distances
        .into_iter()
        .min_by(|closest, other| closest.share.total_cmp(&other.share))
        .map_or(Edge::Right, |closest| closest.edge)
}

impl SplitView {
    pub(super) fn note_drop_place(
        &mut self,
        pane: PaneId,
        event: &DragMoveEvent<DraggedPane>,
        cx: &mut Context<Self>,
    ) {
        let position = event.event.position;
        if !event.bounds.contains(&position) {
            return;
        }
        let place = Neighbour {
            pane,
            edge: nearest_edge(event.bounds, position),
        };
        let is_onto_itself = event.drag(cx).0 == pane;
        let next = Some(place).filter(|_| !is_onto_itself);
        if self.drop_place != next {
            self.drop_place = next;
            cx.notify();
        }
    }

    pub(super) fn drop_pane(&mut self, dragged: DraggedPane, cx: &mut Context<Self>) {
        let Some(place) = self.drop_place.take() else {
            return;
        };
        self.application.update(cx, |application, cx| {
            application.move_pane(dragged.0, place, cx);
        });
        cx.notify();
    }

    pub(super) fn drop_area(
        &self,
        pane: PaneId,
        colours: &WindowColours,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let place = self
            .drop_place
            .filter(|place| place.pane == pane && cx.has_active_drag())?;
        let half = relative(HALF);
        let area = div().absolute().bg(colours.drop_area);
        let area = match place.edge {
            Edge::Left => area.top_0().bottom_0().left_0().w(half),
            Edge::Right => area.top_0().bottom_0().right_0().w(half),
            Edge::Top => area.left_0().right_0().top_0().h(half),
            Edge::Bottom => area.left_0().right_0().bottom_0().h(half),
        };
        Some(area.into_any_element())
    }
}
