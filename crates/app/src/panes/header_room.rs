use gpui::{Pixels, Window};

use crate::app_zoom::drawn_length;
use crate::window::controls::SMALL_TOOL_SIZE;
use crate::window::picture::PICTURE_SLOT_WIDTH;
use crate::window::title_line::TitleLine;

use super::pane_header::{GAP, HEADER_TOOLS, LEFT_PADDING, MARK_SIZE, RIGHT_PADDING};

const NARROWEST_WITH_TOOLS: f32 = 280.0;
const NARROWEST_WITH_PICTURE: f32 = 110.0;
const TAKEN_BY_DIVIDERS_AND_ROUNDING: f32 = 6.0;

pub struct HeaderContent<'header> {
    pub title_line: &'header TitleLine,
    pub note_widths: Vec<Pixels>,
}

pub fn has_room_for_picture(pane_width: Pixels, window: &Window) -> bool {
    pane_width >= drawn_length(NARROWEST_WITH_PICTURE, window)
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
        let marks_and_buttons: Pixels = [MARK_SIZE, PICTURE_SLOT_WIDTH, SMALL_TOOL_SIZE]
            .into_iter()
            .chain(tools)
            .map(|length| drawn_length(length, window) + gap)
            .sum();
        let notes: Pixels = self.note_widths.iter().map(|width| *width + gap).sum();
        let around = LEFT_PADDING + RIGHT_PADDING + TAKEN_BY_DIVIDERS_AND_ROUNDING;
        marks_and_buttons + notes + drawn_length(around, window)
    }
}
