use gpui::{
    Div, FontWeight, ParentElement as _, Styled as _, Svg, Transformation, div, img, percentage,
    svg,
};
use omegaterm_engine::contract::agents::{AgentDescription, AgentStatus, Percentage};

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::arc_turn::ArcTurn;
use crate::application::pane_state::PaneState;
use crate::icons::{agent_icon_path, progress_ring, status_mark};

const AGENT_MARK_CORNER: f32 = 6.0;
const AGENT_MARK_TEXT: f32 = 11.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub status: AgentStatus,
    pub percentage: Option<Percentage>,
    pub turn: ArcTurn,
}

impl Mark {
    pub fn of(pane: &PaneState, turn: ArcTurn) -> Self {
        Self {
            status: pane.status(),
            percentage: pane.percentage(),
            turn,
        }
    }

    pub const fn plain(status: AgentStatus) -> Self {
        Self {
            status,
            percentage: None,
            turn: ArcTurn::STILL,
        }
    }

    pub fn drawn(self, colours: &WindowColours) -> Svg {
        self.shape()
            .flex_none()
            .text_color(colours.mark(self.status))
    }

    fn shape(self) -> Svg {
        if let Some(percentage) = self.percentage {
            return progress_ring(percentage);
        }
        let mark = status_mark(self.status);
        if self.status != AgentStatus::Working {
            return mark;
        }
        let turned = percentage(self.turn.share_of_turn());
        mark.with_transformation(Transformation::rotate(turned))
    }
}

pub fn agent_mark(agent: &AgentDescription, size: f32, colours: &WindowColours) -> Div {
    let frame = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(sized(size));
    match agent_icon_path(&agent.id.0) {
        Some(path) if agent.id.0 == "pi" => {
            frame.child(svg().path(path).size_full().text_color(colours.ink))
        }
        Some(path) => frame.child(img(path).size_full()),
        None => frame
            .rounded(sized(AGENT_MARK_CORNER))
            .bg(colours.ink)
            .text_color(colours.terminal)
            .text_size(sized(AGENT_MARK_TEXT))
            .font_weight(FontWeight::BOLD)
            .child(agent.mark.clone()),
    }
}
