use gpui::{Global, Hsla, rgb};
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::{Colour, ColourPalette};
use omegaterm_engine::settings::contrast::{mix, nearest_readable};

use super::control_colours::{ControlColours, FilledColours, FloatingColours};
use super::exact_colour;

const LINE_STRENGTH: f32 = 0.16;
const HOVER_STRENGTH: f32 = 0.05;
const LABEL_STRENGTH: f32 = 0.08;
const DROP_STRENGTH: f32 = 0.4;
const SELECTED_TEXT_STRENGTH: f32 = 0.25;
const WAITING_STRENGTH: f32 = 0.1;
const THUMB_STRENGTH: f32 = 0.26;
const POINTED_AT_THUMB_STRENGTH: f32 = 0.5;
const LINE_THOUSANDTHS: u32 = 160;
const RAISED_THOUSANDTHS: u32 = 80;
const STRIP_THOUSANDTHS: u32 = 80;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowColours {
    pub terminal: Hsla,
    pub ink: Hsla,
    pub tab_bar: Hsla,
    pub quiet: Hsla,
    pub accent: Hsla,
    pub statuses: StatusColours,
    pub raised: Hsla,
    pub strip: Hsla,
    pub line: Hsla,
    pub hover: Hsla,
    pub label: Hsla,
    pub drop_area: Hsla,
    pub selected_text: Hsla,
    pub waiting_bar: Hsla,
    pub scrollbar_thumb: Hsla,
    pub scrollbar_thumb_pointed_at: Hsla,
    pub controls: ControlColours,
    pub floating: FloatingColours,
    pub see_through: SeeThroughSurfaces,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StatusColours {
    pub working: Hsla,
    pub needs_you: Hsla,
    pub done: Hsla,
    pub failed: Hsla,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeeThroughSurfaces {
    pub tab_bar: Hsla,
    pub raised: Hsla,
    pub pane: Hsla,
    pub divider: Hsla,
}

impl Global for WindowColours {}

impl WindowColours {
    pub fn new(palette: &ColourPalette, opacity: f32) -> Self {
        let colour_of = |role| hsla_of(palette.colour(role));
        let background = palette.colour(ColourRole::Background);
        let foreground = palette.colour(ColourRole::Foreground);
        let tab_bar = palette.colour(ColourRole::TabBar);
        let accent = palette.colour(ColourRole::Accent);
        let ink = hsla_of(foreground);
        let terminal = hsla_of(background);
        let raised = hsla_of(mix(tab_bar, foreground, RAISED_THOUSANDTHS));
        let divider = hsla_of(mix(background, foreground, LINE_THOUSANDTHS));
        Self {
            terminal,
            ink,
            tab_bar: hsla_of(tab_bar),
            quiet: colour_of(ColourRole::QuietText),
            accent: hsla_of(accent),
            statuses: StatusColours {
                working: colour_of(ColourRole::AgentWorking),
                needs_you: colour_of(ColourRole::AgentNeedsYou),
                done: colour_of(ColourRole::AgentDone),
                failed: colour_of(ColourRole::AgentFailed),
            },
            raised,
            strip: hsla_of(mix(tab_bar, accent, STRIP_THOUSANDTHS)),
            line: ink.opacity(LINE_STRENGTH),
            hover: ink.opacity(HOVER_STRENGTH),
            label: ink.opacity(LABEL_STRENGTH),
            drop_area: hsla_of(accent).opacity(DROP_STRENGTH),
            selected_text: hsla_of(accent).opacity(SELECTED_TEXT_STRENGTH),
            waiting_bar: colour_of(ColourRole::AgentNeedsYou).opacity(WAITING_STRENGTH),
            scrollbar_thumb: ink.opacity(THUMB_STRENGTH),
            scrollbar_thumb_pointed_at: ink.opacity(POINTED_AT_THUMB_STRENGTH),
            controls: ControlColours::with_ink(
                ink,
                FilledColours::new(accent, background),
                FilledColours::new(palette.colour(ColourRole::AgentFailed), background),
            ),
            floating: FloatingColours::over(background, ink),
            see_through: SeeThroughSurfaces {
                tab_bar: hsla_of(tab_bar).opacity(opacity),
                raised: raised.opacity(opacity),
                pane: terminal.opacity(opacity),
                divider: divider.opacity(opacity),
            },
        }
    }

    pub fn group_mark(&self, group_colour: Colour) -> Hsla {
        hsla_of(nearest_readable(group_colour, exact_colour(self.raised)))
    }

    pub const fn mark(&self, status: AgentStatus) -> Hsla {
        match status {
            AgentStatus::NeedsYou => self.statuses.needs_you,
            AgentStatus::Failed => self.statuses.failed,
            AgentStatus::Done => self.statuses.done,
            AgentStatus::Working => self.statuses.working,
            AgentStatus::MayBeWaiting | AgentStatus::Stopped | AgentStatus::Idle => self.quiet,
        }
    }

    pub const fn status_text(&self, status: AgentStatus) -> Hsla {
        match status {
            AgentStatus::NeedsYou => self.statuses.needs_you,
            AgentStatus::Failed => self.statuses.failed,
            AgentStatus::Done => self.statuses.done,
            AgentStatus::MayBeWaiting
            | AgentStatus::Working
            | AgentStatus::Stopped
            | AgentStatus::Idle => self.quiet,
        }
    }
}

pub(super) fn hsla_of(colour: Colour) -> Hsla {
    rgb(colour.to_hex()).into()
}
