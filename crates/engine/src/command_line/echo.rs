use std::time::{Duration, Instant};

use crate::shells::adapter::EchoEnd;

const TIME_FOR_AN_UNFINISHED_MESSAGE: Duration = Duration::from_millis(100);
const LINE_BREAK: u8 = b'\n';

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct TypedLine {
    visible: Vec<u8>,
}

impl TypedLine {
    pub fn new(typed: &[u8]) -> Self {
        Self {
            visible: visible_in(typed),
        }
    }

    pub fn end_of_echo(&self, output: &[u8]) -> Option<usize> {
        self.end_of_echo_from(output, 0)
    }

    fn end_of_echo_from(&self, output: &[u8], start: usize) -> Option<usize> {
        let is_whole = |end: &usize| visible_in(&output[..*end]).ends_with(&self.visible);
        let line_breaks = output.iter().enumerate().skip(start);
        line_breaks
            .filter(|(_, byte)| **byte == LINE_BREAK)
            .map(|(line_break, _)| line_break + 1)
            .find(is_whole)
    }
}

fn visible_in(bytes: &[u8]) -> Vec<u8> {
    let visible = bytes.iter().filter(|byte| byte.is_ascii_graphic());
    visible.copied().collect()
}

#[derive(Debug, Default)]
enum EchoState {
    #[default]
    Passing,
    Hiding(HiddenEcho),
    Holding(HeldOutput),
    Discarding {
        since: Instant,
    },
}

#[derive(Debug)]
struct HiddenEcho {
    typed: TypedLine,
    earlier_output: Vec<u8>,
    echo: Vec<u8>,
    searched_length: usize,
}

impl HiddenEcho {
    fn end_in_new_echo(&mut self) -> Option<usize> {
        let end = self
            .typed
            .end_of_echo_from(&self.echo, self.searched_length);
        self.searched_length = self.echo.len();
        end
    }

    fn output_from(&self, position: usize) -> Vec<u8> {
        [&self.earlier_output, &self.echo[position..]].concat()
    }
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

    pub fn line_sent(&mut self, typed: &[u8]) {
        if self.end == EchoEnd::NeverHidden {
            self.state = EchoState::Passing;
            return;
        }
        self.state = EchoState::Hiding(HiddenEcho {
            typed: self.echoed_line(typed).unwrap_or_default(),
            earlier_output: self.release(),
            echo: Vec::new(),
            searched_length: 0,
        });
    }

    pub fn echoed_line(&self, typed: &[u8]) -> Option<TypedLine> {
        (self.end == EchoEnd::AfterTypedLine).then(|| TypedLine::new(typed))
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
                hidden.echo.extend(bytes);
                self.look_for_end_of_echo(now);
                Vec::new()
            }
        }
    }

    pub fn pass_without_holding(&mut self, bytes: Vec<u8>, now: Instant) -> Vec<u8> {
        let mut passed = self.pass(bytes, now);
        if matches!(self.state, EchoState::Holding(_)) {
            passed.extend(self.release());
        }
        passed
    }

    fn look_for_end_of_echo(&mut self, now: Instant) {
        let EchoState::Hiding(hidden) = &mut self.state else {
            return;
        };
        if self.end == EchoEnd::AtEnteredMessage {
            return;
        }
        if let Some(position) = hidden.end_in_new_echo() {
            self.state = EchoState::Holding(HeldOutput {
                bytes: hidden.output_from(position),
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
        if let EchoState::Hiding(hidden) = &self.state {
            self.state = EchoState::Holding(HeldOutput {
                bytes: hidden.output_from(0),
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
            EchoState::Hiding(hidden) => hidden.earlier_output,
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
