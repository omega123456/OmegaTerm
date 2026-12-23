use gpui::{Pixels, Window};

use crate::app_zoom::drawn_length;
use crate::window::controls::SMALL_TOOL_SIZE;
use crate::window::title_line::TitleLine;

use super::pane_header::{
    AGENT_MARK_SIZE, GAP, HEADER_TOOLS, LEFT_PADDING, MARK_SIZE, RIGHT_PADDING,
};

const NARROWEST_WITH_TOOLS: f32 = 280.0;
const TAKEN_BY_DIVIDERS_AND_ROUNDING: f32 = 6.0;

pub struct HeaderContent<'header> {
    pub title_line: &'header TitleLine,
    pub has_agent: bool,
    pub note_widths: Vec<Pixels>,
}

impl HeaderContent<'_> {
    pub fn leaves_room_for_tools(&self, pane_width: Pixels, window: &Window) -> bool {
        if pane_width <= drawn_length(NARROWEST_WITH_TOOLS, window) {
            return false;
        }
        let Some(title_and_project) = self.title_line.width_with_project(window) else {
            return true;
        };
        self.width_beside_title(window) + title_and_project <= pane_width
    }

    fn width_beside_title(&self, window: &Window) -> Pixels {
        let gap = drawn_length(GAP, window);
        let tools = HEADER_TOOLS.iter().map(|_| SMALL_TOOL_SIZE);
        let agent = self.has_agent.then_some(AGENT_MARK_SIZE);
        let marks_and_buttons: Pixels = [MARK_SIZE, SMALL_TOOL_SIZE]
            .into_iter()
            .chain(agent)
            .chain(tools)
            .map(|length| drawn_length(length, window) + gap)
            .sum();
        let notes: Pixels = self.note_widths.iter().map(|width| *width + gap).sum();
        let around = LEFT_PADDING + RIGHT_PADDING + TAKEN_BY_DIVIDERS_AND_ROUNDING;
        marks_and_buttons + notes + drawn_length(around, window)
    }
}
