use std::sync::Arc;
use std::time::{Duration, SystemTime};

use super::activity::ExitStatus;
use super::agents::{AgentDescription, AgentStatus, PanePlace};
use super::identifiers::PaneId;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NoticeKind {
    NeedsYou,
    Failed,
    Done,
    MayBeWaiting,
}

impl NoticeKind {
    pub const fn for_status(status: AgentStatus) -> Option<Self> {
        match status {
            AgentStatus::NeedsYou => Some(Self::NeedsYou),
            AgentStatus::Failed => Some(Self::Failed),
            AgentStatus::Done => Some(Self::Done),
            AgentStatus::MayBeWaiting => Some(Self::MayBeWaiting),
            AgentStatus::Working | AgentStatus::Stopped | AgentStatus::Idle => None,
        }
    }

    pub const fn asks_for_attention(self) -> bool {
        !matches!(self, Self::MayBeWaiting)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Notice {
    pub pane: PaneId,
    pub kind: NoticeKind,
    pub agent: Arc<AgentDescription>,
    pub place: PanePlace,
    pub created: SystemTime,
    pub is_read: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommandNotice {
    pub pane: PaneId,
    pub program: Option<String>,
    pub exit_status: Option<ExitStatus>,
    pub duration: Duration,
    pub place: PanePlace,
    pub created: SystemTime,
}

impl CommandNotice {
    pub fn kind(&self) -> NoticeKind {
        let has_failed = self.exit_status.is_some_and(|status| !status.is_success());
        match has_failed {
            true => NoticeKind::Failed,
            false => NoticeKind::Done,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NoticeEvent {
    Created(Notice),
    CommandEnded(CommandNotice),
    Read(PaneId),
    AllRead,
    Removed(PaneId),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NoticeRequest {
    MarkRead(PaneId),
    MarkAllRead,
}
