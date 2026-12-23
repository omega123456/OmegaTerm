use gpui::{Div, Hsla, InteractiveElement as _, ParentElement as _, Styled as _, Window, div};
use omegaterm_engine::contract::identifiers::PaneId;

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::window::shown_line::shown_line;

use super::pane_header::HEADER_HEIGHT;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusMark {
    WindowInFront,
    WindowInBackground,
}

impl FocusMark {
    pub fn of(window: &Window) -> Self {
        match window.is_window_active() {
            true => Self::WindowInFront,
            false => Self::WindowInBackground,
        }
    }

    pub const fn colour(self, colours: &WindowColours) -> Hsla {
        match self {
            Self::WindowInFront => colours.accent,
            Self::WindowInBackground => colours.quiet,
        }
    }

    const fn name(self) -> &'static str {
        match self {
            Self::WindowInFront => "pane-mark",
            Self::WindowInBackground => "quiet-pane-mark",
        }
    }

    pub fn drawn(self, pane: PaneId, colours: &WindowColours) -> Div {
        let line = shown_line(self.colour(colours))
            .debug_selector(move || format!("{}-{}", self.name(), pane.number()));
        div()
            .absolute()
            .top_0()
            .left_0()
            .h(sized(HEADER_HEIGHT))
            .child(line)
    }
}
