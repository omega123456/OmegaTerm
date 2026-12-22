use std::time::{Duration, Instant};

const QUIET_TIME: Duration = Duration::from_millis(100);
const LONGEST_WAIT: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug)]
struct Reading {
    at: Instant,
    output: Option<Instant>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct ScreenSchedule {
    unread_since: Option<Instant>,
    last_reading: Option<Reading>,
}

impl ScreenSchedule {
    pub(super) const fn starting(now: Instant) -> Self {
        Self {
            unread_since: Some(now),
            last_reading: None,
        }
    }

    pub(super) fn after_output(self, last_output: Option<Instant>, now: Instant) -> Self {
        let is_read = self
            .last_reading
            .is_some_and(|reading| reading.output == last_output);
        if is_read || self.unread_since.is_some() {
            return self;
        }
        Self {
            unread_since: Some(now),
            ..self
        }
    }

    pub(super) const fn after_reading(self, last_output: Option<Instant>, now: Instant) -> Self {
        Self {
            unread_since: None,
            last_reading: Some(Reading {
                at: now,
                output: last_output,
            }),
        }
    }

    pub(super) fn next_reading(&self, last_output: Option<Instant>) -> Option<Instant> {
        let longest_wait_ends = self.unread_since? + LONGEST_WAIT;
        let quiet_from = last_output.map_or(longest_wait_ends, |output| output + QUIET_TIME);
        let wanted = quiet_from.min(longest_wait_ends);
        let earliest = self
            .last_reading
            .map_or(wanted, |reading| reading.at + LONGEST_WAIT);
        Some(wanted.max(earliest))
    }
}
