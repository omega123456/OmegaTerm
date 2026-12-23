use std::fmt::{self, Display};
use std::time::{Duration, Instant};

use anyhow::Context as _;
use gpui::{Keystroke, Modifiers};

use crate::Measurement;
use crate::measured_window::{CommandLineCursor, DrawnFrame};
use crate::report::{Durations, verdict};

const TYPED_TEXT: &str = "echo the quick brown fox jumps over the lazy dog";
const ROUNDS: usize = 4;
const TIME_BETWEEN_KEYS: Duration = Duration::from_millis(50);
const LONGEST_WAIT: Duration = Duration::from_secs(2);
const LONGEST_MEDIAN: Duration = Duration::from_millis(8);
const SPACE: char = ' ';

struct KeySample {
    answer: Duration,
    wait_for_frame: Duration,
    drawing: Duration,
    total: Duration,
}

pub struct TypingReport {
    samples: Vec<KeySample>,
    missed: usize,
}

impl KeySample {
    fn new(pressed: Instant, frame: &DrawnFrame) -> Self {
        Self {
            answer: frame.snapshot_arrived - pressed,
            wait_for_frame: frame.began - frame.snapshot_arrived,
            drawing: frame.finished - frame.began,
            total: frame.finished - pressed,
        }
    }
}

pub async fn measure(measurement: &mut Measurement) -> anyhow::Result<TypingReport> {
    let mut report = TypingReport {
        samples: Vec::new(),
        missed: 0,
    };
    for _ in 0..ROUNDS {
        let empty_line = clear_line(measurement).await?;
        for (position, character) in TYPED_TEXT.chars().enumerate() {
            let pressed = press(key_of(character), measurement)?;
            let expected = empty_line.moved_by(position + 1);
            let frame = frame_with_cursor(expected, measurement).await;
            report.note(pressed, frame);
            measurement.pause(TIME_BETWEEN_KEYS).await;
        }
    }
    clear_line(measurement).await?;
    Ok(report)
}

async fn clear_line(measurement: &mut Measurement) -> anyhow::Result<CommandLineCursor> {
    press(key("a"), measurement)?;
    measurement.pause(TIME_BETWEEN_KEYS).await;
    measurement.forget_earlier_frames();
    press(emptying_keys(), measurement)?;
    let frame = measurement.next_frame_within(LONGEST_WAIT).await;
    frame
        .and_then(|frame| frame.cursor)
        .context("the command line did not become empty")
}

fn key(name: &str) -> Keystroke {
    Keystroke {
        key: name.into(),
        ..Keystroke::default()
    }
}

fn key_of(character: char) -> Keystroke {
    match character {
        SPACE => key("space"),
        _ => key(&character.to_string()),
    }
}

fn emptying_keys() -> Keystroke {
    Keystroke {
        modifiers: Modifiers::control(),
        ..key("u")
    }
}

fn press(keystroke: Keystroke, measurement: &mut Measurement) -> anyhow::Result<Instant> {
    let pressed = Instant::now();
    measurement
        .window
        .update(&mut measurement.cx, |_, window, cx| {
            window.dispatch_keystroke(keystroke, cx);
        })?;
    Ok(pressed)
}

async fn frame_with_cursor(
    expected: CommandLineCursor,
    measurement: &mut Measurement,
) -> Option<DrawnFrame> {
    loop {
        let frame = measurement.next_frame_within(LONGEST_WAIT).await?;
        if frame.cursor == Some(expected) {
            return Some(frame);
        }
    }
}

impl TypingReport {
    fn note(&mut self, pressed: Instant, frame: Option<DrawnFrame>) {
        match frame {
            Some(frame) => self.samples.push(KeySample::new(pressed, &frame)),
            None => self.missed += 1,
        }
    }

    fn part(&self, name: &'static str, pick: fn(&KeySample) -> Duration) -> Durations {
        Durations::new(name, self.samples.iter().map(pick))
    }
}

impl Display for TypingReport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let total = self.part("key press to drawn frame", |sample| sample.total);
        let is_met = total.median() <= LONGEST_MEDIAN && self.missed == 0;
        let count = self.samples.len();
        writeln!(formatter, "\nTyping into one of four panes, {count} keys")?;
        let answer = self.part("answer of the command line", |sample| sample.answer);
        writeln!(formatter, "{answer}")?;
        let wait = self.part("wait for the frame", |sample| sample.wait_for_frame);
        writeln!(formatter, "{wait}")?;
        let drawing = self.part("drawing the window", |sample| sample.drawing);
        writeln!(formatter, "{drawing}")?;
        writeln!(formatter, "{total}")?;
        writeln!(formatter, "  keys that never appeared: {}", self.missed)?;
        let target = "median of 8 ms or less, no missed keys";
        writeln!(formatter, "  target: {target}: {}", verdict(is_met))
    }
}
