use std::time::{Duration, Instant};

use super::rules::ScreenReading;
use crate::contract::agents::AgentStatus;

const TIME_UNTIL_MAY_BE_WAITING: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum WorkEnding {
    Interrupted,
    Seen,
    Unseen,
}

impl WorkEnding {
    const fn status(self) -> AgentStatus {
        match self {
            Self::Interrupted => AgentStatus::Stopped,
            Self::Seen => AgentStatus::Idle,
            Self::Unseen => AgentStatus::Done,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct StatusHistory {
    status: AgentStatus,
    since: Instant,
    was_working: bool,
    unrecognised_since: Option<Instant>,
}

impl StatusHistory {
    pub(super) const fn starting(now: Instant) -> Self {
        Self {
            status: AgentStatus::Idle,
            since: now,
            was_working: false,
            unrecognised_since: None,
        }
    }

    pub(super) const fn status(&self) -> AgentStatus {
        self.status
    }

    pub(super) const fn since(&self) -> Instant {
        self.since
    }

    pub(super) fn after_question(self, now: Instant) -> Self {
        Self {
            was_working: false,
            ..self.recognised_as(AgentStatus::NeedsYou, now)
        }
    }

    pub(super) fn after_work_seen(self, now: Instant) -> Self {
        Self {
            was_working: true,
            ..self.recognised_as(AgentStatus::Working, now)
        }
    }

    pub(super) fn after_idle(self, ending: WorkEnding, now: Instant) -> Self {
        Self {
            was_working: false,
            ..self.recognised_as(self.status_when_idle(ending), now)
        }
    }

    const fn status_when_idle(&self, ending: WorkEnding) -> AgentStatus {
        if self.was_working {
            return ending.status();
        }
        match self.status {
            AgentStatus::Done | AgentStatus::Stopped => self.status,
            _ => AgentStatus::Idle,
        }
    }

    pub(super) const fn after_viewer(self) -> Self {
        Self {
            unrecognised_since: None,
            ..self
        }
    }

    pub(super) fn after_unrecognised(self, now: Instant) -> Self {
        Self {
            unrecognised_since: self.unrecognised_since.or(Some(now)),
            ..self
        }
    }

    pub(super) fn after_screen_change(self, now: Instant) -> Self {
        if self.status != AgentStatus::MayBeWaiting {
            return self;
        }
        self.with_status(self.status_before_waiting(), now)
    }

    const fn status_before_waiting(&self) -> AgentStatus {
        if self.was_working {
            return AgentStatus::Working;
        }
        AgentStatus::Idle
    }

    pub(super) fn after_being_seen(self, now: Instant) -> Self {
        if self.status != AgentStatus::Done {
            return self;
        }
        self.with_status(AgentStatus::Idle, now)
    }

    pub(super) fn after_program_ended(self, status: AgentStatus, now: Instant) -> Self {
        self.recognised_as(status, now)
    }

    pub(super) fn after_standing_still(self, still_since: Instant, now: Instant) -> Self {
        let is_time = self
            .may_be_waiting_from(still_since)
            .is_some_and(|start| start <= now);
        if !is_time {
            return self;
        }
        self.with_status(AgentStatus::MayBeWaiting, now)
    }

    pub(super) fn may_be_waiting_from(&self, still_since: Instant) -> Option<Instant> {
        let keeps_its_status = matches!(self.status, AgentStatus::Done | AgentStatus::MayBeWaiting);
        let unrecognised_since = self.unrecognised_since.filter(|_| !keeps_its_status)?;
        Some(unrecognised_since.max(still_since) + TIME_UNTIL_MAY_BE_WAITING)
    }

    fn recognised_as(self, status: AgentStatus, now: Instant) -> Self {
        Self {
            unrecognised_since: None,
            ..self.with_status(status, now)
        }
    }

    fn with_status(self, status: AgentStatus, now: Instant) -> Self {
        if self.status == status {
            return self;
        }
        Self {
            status,
            since: now,
            ..self
        }
    }
}

pub(super) struct ReadingContext {
    pub(super) can_recognise_idle: bool,
    pub(super) ending: WorkEnding,
    pub(super) now: Instant,
}

impl StatusHistory {
    pub(super) fn after_reading(self, reading: ScreenReading, context: &ReadingContext) -> Self {
        let now = context.now;
        match reading {
            ScreenReading::NeedsYou => self.after_question(now),
            ScreenReading::Working => self.after_work_seen(now),
            ScreenReading::Idle => self.after_idle(context.ending, now),
            ScreenReading::KeepStatus => self.after_viewer(),
            ScreenReading::Unrecognised if context.can_recognise_idle => {
                self.after_unrecognised(now)
            }
            ScreenReading::Unrecognised => self.after_idle(context.ending, now),
        }
    }
}
