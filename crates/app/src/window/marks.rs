use gpui::{
    Div, FontWeight, ParentElement as _, Styled as _, Svg, Transformation, div, img, percentage,
    svg,
};
use omegaterm_engine::contract::agents::{AgentDescription, AgentStatus, Percentage};

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::arc_turn::ArcTurn;
use crate::application::pane_state::PaneState;
use crate::icons::{ControlIcon, agent_icon_path, control_icon, progress_ring, status_mark};

pub const BRANCH_MARK_SIZE: f32 = 12.0;
const LARGEST_AGENT_CORNER: f32 = 6.0;
const LARGEST_AGENT_TEXT: f32 = 11.0;
const CORNER_SHARE_OF_AGENT_MARK: f32 = 0.3;
const TEXT_SHARE_OF_AGENT_MARK: f32 = 0.6;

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

pub fn branch_mark(colours: &WindowColours) -> Svg {
    control_icon(ControlIcon::Branch)
        .flex_none()
        .size(sized(BRANCH_MARK_SIZE))
        .text_color(colours.quiet)
}

pub fn agent_mark(agent: &AgentDescription, size: f32, colours: &WindowColours) -> Div {
    let frame = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(sized(size));
    let corner = LARGEST_AGENT_CORNER.min(size * CORNER_SHARE_OF_AGENT_MARK);
    let text_size = LARGEST_AGENT_TEXT.min(size * TEXT_SHARE_OF_AGENT_MARK);
    match agent_icon_path(&agent.id.0) {
        Some(path) if agent.id.0 == "pi" => {
            frame.child(svg().path(path).size_full().text_color(colours.ink))
        }
        Some(path) => frame.child(img(path).size_full()),
        None => frame
            .rounded(sized(corner))
            .bg(colours.ink)
            .text_color(colours.terminal)
            .text_size(sized(text_size))
            .font_weight(FontWeight::BOLD)
            .child(agent.mark.clone()),
    }
}
