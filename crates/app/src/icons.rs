use gpui::{SharedString, Svg, svg};
use omegaterm_engine::contract::agents::{AgentStatus, Percentage};
use omegaterm_engine::contract::layout::TabIcon;

use crate::bundled_assets::own_icon_path;

const RING_LENGTH: f64 = 53.4;
const FULL_PERCENTAGE: f64 = 100.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ControlIcon {
    Sidebar,
    SplitRight,
    SplitDown,
    Zoom,
    Sliders,
    Bell,
    Plus,
    More,
    Close,
    Reset,
    Download,
    Check,
    Chevron,
    Grip,
    Layouts,
    Snapshots,
    Branch,
    Robot,
    Search,
}

impl ControlIcon {
    pub const ALL: [Self; 19] = [
        Self::Sidebar,
        Self::SplitRight,
        Self::SplitDown,
        Self::Zoom,
        Self::Sliders,
        Self::Bell,
        Self::Plus,
        Self::More,
        Self::Close,
        Self::Reset,
        Self::Download,
        Self::Check,
        Self::Chevron,
        Self::Grip,
        Self::Layouts,
        Self::Snapshots,
        Self::Branch,
        Self::Robot,
        Self::Search,
    ];

    const fn name(self) -> &'static str {
        match self {
            Self::Sidebar => "sidebar",
            Self::SplitRight => "split_right",
            Self::SplitDown => "split_down",
            Self::Zoom => "zoom",
            Self::Sliders => "sliders",
            Self::Bell => "bell",
            Self::Plus => "plus",
            Self::More => "more",
            Self::Close => "close",
            Self::Reset => "reset",
            Self::Download => "download",
            Self::Check => "check",
            Self::Chevron => "chevron",
            Self::Grip => "grip",
            Self::Layouts => "layouts",
            Self::Snapshots => "snapshots",
            Self::Branch => "branch",
            Self::Robot => "robot",
            Self::Search => "search",
        }
    }
}

pub fn agent_icon_path(agent_id: &str) -> Option<SharedString> {
    match agent_id {
        "agy" | "claude" | "codex" | "gemini" | "pi" => {
            Some(own_icon_path(&format!("agent/{agent_id}.svg")))
        }
        _ => None,
    }
}

pub fn tab_icon_path(icon: TabIcon) -> SharedString {
    own_icon_path(&format!("tab/{icon}.svg"))
}

pub fn control_icon_path(icon: ControlIcon) -> SharedString {
    own_icon_path(&format!("control/{}.svg", icon.name()))
}

pub fn status_mark_path(status: AgentStatus) -> SharedString {
    own_icon_path(&format!("status/{status}.svg"))
}

pub fn tab_icon(icon: TabIcon) -> Svg {
    svg().path(tab_icon_path(icon))
}

pub fn control_icon(icon: ControlIcon) -> Svg {
    svg().path(control_icon_path(icon))
}

pub fn status_mark(status: AgentStatus) -> Svg {
    svg().path(status_mark_path(status))
}

pub fn progress_ring(percentage: Percentage) -> Svg {
    svg().data(progress_ring_drawing(percentage).as_bytes())
}

fn progress_ring_drawing(percentage: Percentage) -> String {
    let filled_length = f64::from(percentage.value()) / FULL_PERCENTAGE * RING_LENGTH;
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="4">
  <circle cx="12" cy="12" r="8.5" opacity="0.28"/>
  <circle cx="12" cy="12" r="8.5" stroke-dasharray="{filled_length} {RING_LENGTH}" transform="rotate(-90 12 12)"/>
</svg>"#
    )
}
