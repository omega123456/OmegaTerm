use std::sync::Arc;
use std::time::Instant;

use serde::{Deserialize, Serialize};

use super::activity::ExitStatus;
use super::identifiers::PaneId;
use super::shells::ShellId;

const FULL_PERCENTAGE: u8 = 100;

named_choices! {
    pub enum AgentStatus {
        NeedsYou => "needs_you",
        Failed => "failed",
        Done => "done",
        MayBeWaiting => "may_be_waiting",
        Working => "working",
        Stopped => "stopped",
        Idle => "idle",
    }
}

impl AgentStatus {
    pub const fn label(self) -> &'static str {
        match self {
            Self::NeedsYou => "Needs you",
            Self::Failed => "Failed",
            Self::Done => "Done",
            Self::MayBeWaiting => "May be waiting",
            Self::Working => "Working",
            Self::Stopped => "Stopped",
            Self::Idle => "Idle",
        }
    }

    pub fn most_urgent(statuses: impl IntoIterator<Item = Self>) -> Option<Self> {
        statuses.into_iter().min()
    }
}

#[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct AgentId(pub String);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AgentDescription {
    pub id: AgentId,
    pub name: String,
    pub mark: String,
    pub pastes_images_with_alt_v_on_windows: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AgentReport {
    pub agent: Arc<AgentDescription>,
    pub status: AgentStatus,
    pub status_since: Instant,
    pub current_action: Option<String>,
    pub percentage: Option<Percentage>,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Percentage(u8);

impl Percentage {
    pub fn limited(value: u8) -> Self {
        Self(value.min(FULL_PERCENTAGE))
    }

    pub const fn value(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProgressKind {
    Normal,
    Failed,
    Unmeasured,
    Paused,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Progress {
    pub kind: ProgressKind,
    pub percentage: Option<Percentage>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ScreenText {
    pub lines: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PaneVisibility {
    pub is_on_screen: bool,
    pub is_app_in_front: bool,
}

impl PaneVisibility {
    pub const fn can_person_see_it(self) -> bool {
        self.is_on_screen && self.is_app_in_front
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PanePlace {
    pub tab_name: String,
    pub project: Option<String>,
    pub branch: Option<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PaneProcesses {
    pub shell: Option<u32>,
    pub foreground_group: Option<u32>,
    pub known_programs: Option<Vec<u32>>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CommandFacts {
    pub running_since: Option<Instant>,
    pub last_exit_status: Option<ExitStatus>,
    pub text: Option<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ScreenFacts {
    pub live_bottom: Arc<ScreenText>,
    pub title: String,
    pub progress_code: String,
    pub progress: Option<Progress>,
    pub last_output: Option<Instant>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PaneFacts {
    pub pane: PaneId,
    pub place: PanePlace,
    pub processes: PaneProcesses,
    pub command: CommandFacts,
    pub screen: ScreenFacts,
    pub last_interrupt_key: Option<Instant>,
    pub last_control_c: Option<Instant>,
    pub visibility: PaneVisibility,
    pub shell: Option<ShellId>,
}

impl PaneFacts {
    pub fn new(pane: PaneId) -> Self {
        Self {
            pane,
            place: PanePlace::default(),
            processes: PaneProcesses::default(),
            command: CommandFacts::default(),
            screen: ScreenFacts::default(),
            last_interrupt_key: None,
            last_control_c: None,
            visibility: PaneVisibility::default(),
            shell: None,
        }
    }
}
