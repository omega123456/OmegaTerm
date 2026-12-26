use gpui::{
    App, Bounds, Context, Div, DragMoveEvent, FontWeight, InteractiveElement as _,
    ParentElement as _, Pixels, Point, Styled as _, div, relative,
};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::workspace::split_tree::{Edge, Neighbour};

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::agent_offers::AgentDropArea;
use crate::application::changing::PaneMove;
use crate::tab_bar::dragging::DraggedPane;

use super::split_view::SplitView;

const HALF: f32 = 0.5;
const LABEL_PADDING: f32 = 10.0;
const SMALL_LABEL_PADDING: f32 = 4.0;
const LABEL_CORNER: f32 = 6.0;
const MOST_NAMES: usize = 4;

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

pub fn move_under_pointer(
    pane: PaneId,
    event: &DragMoveEvent<DraggedPane>,
    cx: &App,
) -> Option<PaneMove> {
    let position = event.event.position;
    event.bounds.contains(&position).then(|| PaneMove {
        moved: event.drag(cx).0,
        target: Neighbour {
            pane,
            edge: nearest_edge(event.bounds, position),
        },
    })
}

impl SplitView {
    pub(super) fn note_wanted_move(&mut self, wanted: PaneMove, cx: &mut Context<Self>) {
        if self.wanted_move != Some(wanted) {
            self.wanted_move = Some(wanted);
            cx.notify();
        }
    }

    pub(super) fn drop_pane(&mut self, cx: &mut Context<Self>) {
        if let Some(wanted) = self.wanted_move.take() {
            self.application
                .update(cx, |application, cx| application.move_pane(wanted, cx));
        }
        cx.notify();
    }

    pub(super) fn drop_edge(&self, pane: PaneId, cx: &Context<Self>) -> Option<Edge> {
        let wanted = self.wanted_move.filter(|_| cx.has_active_drag())?;
        let is_onto_itself = wanted.moved == wanted.target.pane;
        let is_here = wanted.target.pane == pane && !is_onto_itself;
        is_here.then_some(wanted.target.edge)
    }
}

pub fn drop_area(edge: Edge, colours: &WindowColours) -> Div {
    let half = relative(HALF);
    let area = div()
        .debug_selector(|| "drop-area".into())
        .absolute()
        .bg(colours.drop_area);
    match edge {
        Edge::Left => area.top_0().bottom_0().left_0().w(half),
        Edge::Right => area.top_0().bottom_0().right_0().w(half),
        Edge::Top => area.left_0().right_0().top_0().h(half),
        Edge::Bottom => area.left_0().right_0().bottom_0().h(half),
    }
}

pub fn area_for_agents(agents: &AgentDropArea, colours: &WindowColours) -> Div {
    let share = |part: f64| relative(Pixels::from(part).as_f32());
    let names = agents.names.iter().take(MOST_NAMES).cloned();
    let label = div()
        .px(sized(LABEL_PADDING))
        .py(sized(SMALL_LABEL_PADDING))
        .rounded(sized(LABEL_CORNER))
        .bg(colours.accent)
        .text_color(colours.terminal)
        .font_weight(FontWeight::SEMIBOLD)
        .overflow_hidden()
        .children(names.map(|name| div().truncate().child(name)));
    div()
        .debug_selector(|| "area-for-agents".into())
        .absolute()
        .left(share(agents.area.left))
        .top(share(agents.area.top))
        .w(share(agents.area.width))
        .h(share(agents.area.height))
        .flex()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .border_2()
        .border_color(colours.accent)
        .bg(colours.drop_area)
        .child(label)
}
