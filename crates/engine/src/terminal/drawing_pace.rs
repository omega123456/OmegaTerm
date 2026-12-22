use std::time::{Duration, Instant};

const QUIET_TIME: Duration = Duration::from_millis(2);
const LONGEST_DELAY: Duration = Duration::from_millis(12);

#[derive(Clone, Copy, Debug)]
struct WaitingChange {
    first: Instant,
    last: Instant,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DrawingPace {
    waiting: Option<WaitingChange>,
}

impl DrawingPace {
    pub fn note_change(&mut self, now: Instant) {
        let first = self.waiting.map_or(now, |waiting| waiting.first);
        self.waiting = Some(WaitingChange { first, last: now });
    }

    pub fn due(&self) -> Option<Instant> {
        self.waiting
            .map(|waiting| (waiting.last + QUIET_TIME).min(waiting.first + LONGEST_DELAY))
    }

    pub fn take_due_change(&mut self, now: Instant) -> bool {
        let is_due = self.due().is_some_and(|due| due <= now);
        if is_due {
            self.waiting = None;
        }
        is_due
    }
}
