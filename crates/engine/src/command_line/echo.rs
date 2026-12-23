use std::time::{Duration, Instant};

use crate::shells::adapter::EchoEnd;

const TIME_FOR_AN_UNFINISHED_MESSAGE: Duration = Duration::from_millis(100);
const LINE_BREAK: u8 = b'\n';

#[derive(Debug, Default)]
enum EchoState {
    #[default]
    Passing,
    Hiding(Vec<u8>),
    Holding(HeldOutput),
    Discarding {
        since: Instant,
    },
}

#[derive(Debug)]
struct HeldOutput {
    bytes: Vec<u8>,
    since: Instant,
}

#[derive(Debug)]
pub struct EchoFilter {
    end: EchoEnd,
    state: EchoState,
}

impl EchoFilter {
    pub fn new(end: EchoEnd) -> Self {
        Self {
            end,
            state: EchoState::default(),
        }
    }

    pub fn command_sent(&mut self) {
        self.state = match self.end {
            EchoEnd::NeverHidden => EchoState::Passing,
            EchoEnd::AtEnteredMessage | EchoEnd::AtFirstLineBreak => EchoState::Hiding(Vec::new()),
        };
    }

    pub fn discard_until_released(&mut self, now: Instant) {
        self.state = EchoState::Discarding { since: now };
    }

    pub const fn discarding_since(&self) -> Option<Instant> {
        match self.state {
            EchoState::Discarding { since } => Some(since),
            _ => None,
        }
    }

    pub fn pass(&mut self, bytes: Vec<u8>, now: Instant) -> Vec<u8> {
        match &mut self.state {
            EchoState::Passing => bytes,
            EchoState::Discarding { .. } => Vec::new(),
            EchoState::Holding(held) => {
                held.bytes.extend(bytes);
                Vec::new()
            }
            EchoState::Hiding(hidden) => {
                hidden.extend(&bytes);
                self.look_for_line_break(&bytes, now);
                Vec::new()
            }
        }
    }

    fn look_for_line_break(&mut self, bytes: &[u8], now: Instant) {
        if self.end != EchoEnd::AtFirstLineBreak {
            return;
        }
        if let Some(position) = bytes.iter().position(|byte| *byte == LINE_BREAK) {
            self.state = EchoState::Holding(HeldOutput {
                bytes: bytes[position + 1..].to_vec(),
                since: now,
            });
        }
    }

    pub fn entered(&mut self, now: Instant) {
        if self.is_hiding() {
            self.state = EchoState::Holding(HeldOutput {
                bytes: Vec::new(),
                since: now,
            });
        }
    }

    pub fn stop_hiding(&mut self, now: Instant) {
        if let EchoState::Hiding(hidden) = &mut self.state {
            self.state = EchoState::Holding(HeldOutput {
                bytes: std::mem::take(hidden),
                since: now,
            });
        }
    }

    pub const fn is_hiding(&self) -> bool {
        matches!(self.state, EchoState::Hiding(_))
    }

    pub const fn is_discarding(&self) -> bool {
        matches!(self.state, EchoState::Discarding { .. })
    }

    pub fn release(&mut self) -> Vec<u8> {
        match std::mem::take(&mut self.state) {
            EchoState::Holding(held) => held.bytes,
            _ => Vec::new(),
        }
    }

    pub fn is_release_due(&self, now: Instant) -> bool {
        self.release_due().is_some_and(|due| due <= now)
    }

    pub fn release_due(&self) -> Option<Instant> {
        let EchoState::Holding(held) = &self.state else {
            return None;
        };
        let is_announced = self.end == EchoEnd::AtEnteredMessage;
        (!is_announced).then(|| held.since + TIME_FOR_AN_UNFINISHED_MESSAGE)
    }
}
