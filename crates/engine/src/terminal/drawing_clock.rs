use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender, unbounded};

pub struct DrawingClock {
    wanted: Sender<Instant>,
    rings: Receiver<Instant>,
    is_running: bool,
}

impl DrawingClock {
    pub fn start() -> Self {
        let (wanted, moments) = unbounded();
        let (ring, rings) = unbounded();
        thread::spawn(move || ring_at_each(&moments, &ring));
        Self {
            wanted,
            rings,
            is_running: false,
        }
    }

    pub fn rings(&self) -> Receiver<Instant> {
        self.rings.clone()
    }

    pub fn ring_at(&mut self, moment: Option<Instant>) {
        let Some(moment) = moment.filter(|_| !self.is_running) else {
            return;
        };
        self.is_running = self.wanted.send(moment).is_ok();
    }

    pub const fn note_ring(&mut self) {
        self.is_running = false;
    }
}

fn ring_at_each(moments: &Receiver<Instant>, ring: &Sender<Instant>) {
    while let Ok(moment) = moments.recv() {
        sleep_until(moment);
        if ring.send(Instant::now()).is_err() {
            return;
        }
    }
}

fn sleep_until(moment: Instant) {
    while let Some(remaining) = time_left_until(moment) {
        // Windows ends a wait on a channel up to 16 ms late, at the next tick of its clock, but a sleep on time.
        thread::sleep(remaining);
    }
}

fn time_left_until(moment: Instant) -> Option<Duration> {
    let remaining = moment.saturating_duration_since(Instant::now());
    Some(remaining).filter(|remaining| !remaining.is_zero())
}
