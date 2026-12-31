use std::time::{Duration, Instant};

const QUIET_TIME: Duration = Duration::from_millis(2);
const LONGEST_DELAY: Duration = Duration::from_millis(12);

#[derive(Clone, Copy, Debug)]
struct WaitingChange {
    due: Instant,
    deadline: Instant,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DrawingPace {
    waiting: Option<WaitingChange>,
}

impl DrawingPace {
    pub fn note_change(&mut self, now: Instant) {
        let deadline = self
            .waiting
            .map_or(now + LONGEST_DELAY, |change| change.deadline);
        let due = (now + QUIET_TIME).min(deadline);
        self.waiting = Some(WaitingChange { due, deadline });
    }

    pub fn note_scroll(&mut self, now: Instant) {
        let scroll_due = now + QUIET_TIME;
        let fixed = self.due().map_or(scroll_due, |due| due.min(scroll_due));
        self.waiting = Some(WaitingChange {
            due: fixed,
            deadline: fixed,
        });
    }

    pub fn due(&self) -> Option<Instant> {
        self.waiting.map(|change| change.due)
    }

    pub fn take_due_change(&mut self, now: Instant) -> bool {
        let is_due = self.due().is_some_and(|due| due <= now);
        if is_due {
            self.waiting = None;
        }
        is_due
    }
}
