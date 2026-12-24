use std::sync::Arc;

use gpui::{
    AnyElement, Div, FontWeight, IntoElement as _, ParentElement as _, Styled as _, Svg, div,
};
use omegaterm_engine::contract::agents::{AgentDescription, AgentId};
use omegaterm_engine::contract::layout::TabIcon;
use omegaterm_engine::contract::shells::ShellId;

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::pane_state::PaneState;
use crate::application::whereabouts::Whereabouts;
use crate::icons::tab_icon;

use super::marks::agent_mark;
use super::shell_letters::letters_of;

pub const PICTURE_SLOT_WIDTH: f32 = 28.0;
const MARK_WIDTH: f32 = 28.0;
const LETTERS_HEIGHT: f32 = 20.0;
const BANDED_LETTERS_HEIGHT: f32 = 24.0;
const OUTLINE: f32 = 1.0;
const CORNER: f32 = 4.0;
const LETTERS_SIZE: f32 = 10.0;
const BAND_HEIGHT: f32 = 10.0;
const BAND_CORNER: f32 = 2.0;
const BAND_TEXT_SIZE: f32 = 8.0;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PictureKind {
    Icon(TabIcon),
    Agent(Arc<AgentDescription>),
    Shell(ShellId),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Picture {
    pub kind: PictureKind,
    pub band: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PicturePlace {
    Tab,
    IconOnlyTab,
    Pane,
}

struct PictureSizes {
    icon: f32,
    agent: f32,
    under_a_band: f32,
    banded_height: f32,
}

impl PicturePlace {
    const fn sizes(self) -> PictureSizes {
        match self {
            Self::Tab => PictureSizes {
                icon: 20.0,
                agent: 24.0,
                under_a_band: 15.0,
                banded_height: 28.0,
            },
            Self::IconOnlyTab => PictureSizes {
                icon: 20.0,
                agent: 24.0,
                under_a_band: 12.0,
                banded_height: 24.0,
            },
            Self::Pane => PictureSizes {
                icon: 20.0,
                agent: 20.0,
                under_a_band: 12.0,
                banded_height: 24.0,
            },
        }
    }
}

impl Picture {
    pub fn own_icon(icon: TabIcon, whereabouts: &Whereabouts) -> Self {
        Self {
            kind: PictureKind::Icon(icon),
            band: whereabouts.band(),
        }
    }

    pub fn of_pane(pane: &PaneState) -> Self {
        let whereabouts = Whereabouts::of(pane);
        if let Some(report) = &pane.agent {
            return Self {
                kind: PictureKind::Agent(Arc::clone(&report.agent)),
                band: whereabouts.band(),
            };
        }
        match whereabouts {
            Whereabouts::Server(_) => Self {
                kind: PictureKind::Icon(TabIcon::Server),
                band: None,
            },
            Whereabouts::ThisComputer(_) | Whereabouts::Linux(_) => Self::of_shell(&pane.shell),
        }
    }

    pub fn of_shell(shell: &ShellId) -> Self {
        Self {
            kind: PictureKind::Shell(shell.clone()),
            band: Whereabouts::of_shell(shell).band(),
        }
    }

    pub const fn has_letters(&self) -> bool {
        self.band.is_some() || matches!(self.kind, PictureKind::Shell(_))
    }

    pub fn shows_agent(&self, id: &AgentId) -> bool {
        matches!(&self.kind, PictureKind::Agent(agent) if agent.id == *id)
    }

    pub fn drawn(&self, place: PicturePlace, colours: &WindowColours) -> AnyElement {
        let sizes = place.sizes();
        if let Some(band) = self.band {
            return self
                .outline_under_a_band(&sizes, colours)
                .child(drawn_band(band, colours))
                .child(self.under_a_band(&sizes, colours))
                .into_any_element();
        }
        match &self.kind {
            PictureKind::Icon(icon) => quiet_icon(*icon, sizes.icon, colours).into_any_element(),
            PictureKind::Agent(agent) => agent_mark(agent, sizes.agent, colours).into_any_element(),
            PictureKind::Shell(shell) => outline(LETTERS_HEIGHT, colours)
                .child(drawn_letters(shell, colours))
                .into_any_element(),
        }
    }

    pub fn in_pane_slot(&self, colours: &WindowColours) -> Div {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(sized(PICTURE_SLOT_WIDTH))
            .child(self.drawn(PicturePlace::Pane, colours))
    }

    fn outline_under_a_band(&self, sizes: &PictureSizes, colours: &WindowColours) -> Div {
        let height = match self.kind {
            PictureKind::Shell(_) => BANDED_LETTERS_HEIGHT,
            PictureKind::Icon(_) | PictureKind::Agent(_) => sizes.banded_height,
        };
        outline(height, colours)
    }

    fn under_a_band(&self, sizes: &PictureSizes, colours: &WindowColours) -> Div {
        let size = sizes.under_a_band;
        let picture = match &self.kind {
            PictureKind::Icon(icon) => quiet_icon(*icon, size, colours).into_any_element(),
            PictureKind::Agent(agent) => agent_mark(agent, size, colours).into_any_element(),
            PictureKind::Shell(shell) => drawn_letters(shell, colours).into_any_element(),
        };
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .items_center()
            .justify_center()
            .child(picture)
    }
}

fn quiet_icon(icon: TabIcon, size: f32, colours: &WindowColours) -> Svg {
    tab_icon(icon)
        .flex_none()
        .size(sized(size))
        .text_color(colours.quiet)
}

fn outline(height: f32, colours: &WindowColours) -> Div {
    div()
        .flex()
        .flex_none()
        .flex_col()
        .justify_center()
        .w(sized(MARK_WIDTH))
        .h(sized(height))
        .border(sized(OUTLINE))
        .border_color(colours.quiet)
        .rounded(sized(CORNER))
        .overflow_hidden()
}

fn drawn_band(text: &'static str, colours: &WindowColours) -> Div {
    small_bold_text(BAND_TEXT_SIZE)
        .h(sized(BAND_HEIGHT))
        .line_height(sized(BAND_HEIGHT))
        .rounded_t(sized(BAND_CORNER))
        .bg(colours.quiet)
        .text_color(colours.tab_bar)
        .child(text)
}

fn drawn_letters(shell: &ShellId, colours: &WindowColours) -> Div {
    small_bold_text(LETTERS_SIZE)
        .line_height(sized(LETTERS_SIZE))
        .text_color(colours.ink)
        .child(letters_of(shell))
}

fn small_bold_text(size: f32) -> Div {
    div()
        .flex()
        .flex_none()
        .w_full()
        .justify_center()
        .whitespace_nowrap()
        .text_size(sized(size))
        .font_weight(FontWeight::BOLD)
}
