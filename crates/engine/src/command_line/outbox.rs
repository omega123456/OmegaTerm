use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::completions::TypedText;
use crate::shells::posix_paths::path_for_fish;

const TIME_TO_ANSWER: Duration = Duration::from_secs(1);
const TIME_TO_ANSWER_SYNC: Duration = Duration::from_millis(50);
const TIME_BETWEEN_WRITES: Duration = Duration::from_millis(100);
const MOST_WRITES: usize = 5;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FishMessage {
    Prompt { folder: PathBuf, prompt: String },
    Edit(TypedText),
    Insert(String),
    Remember(String),
    ReadNames,
    MergeHistory,
    Sync,
}

impl FishMessage {
    fn values(self) -> Vec<String> {
        match self {
            Self::Prompt { folder, prompt } => {
                vec!["prompt".into(), path_for_fish(&folder), prompt]
            }
            Self::Edit(typed) => vec!["edit".into(), typed.text, typed.cursor.to_string()],
            Self::Insert(text) => vec!["insert".into(), text],
            Self::Remember(command) => vec!["remember".into(), command],
            Self::ReadNames => vec!["names".into()],
            Self::MergeHistory => vec!["merge".into()],
            Self::Sync => vec!["sync".into()],
        }
    }

    const fn time_to_answer(&self) -> Duration {
        match self {
            Self::Sync => TIME_TO_ANSWER_SYNC,
            _ => TIME_TO_ANSWER,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Delivery {
    Keys(Vec<u8>),
    Message(FishMessage),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AfterFailedWrite {
    WritesAgain,
    GivesUp,
}

#[derive(Clone, Copy, Debug)]
enum RepeatedStep {
    Reading,
    Writing,
}

#[derive(Clone, Copy, Debug)]
struct Repeat {
    step: RepeatedStep,
    due: Instant,
}

impl Repeat {
    fn of_reading(now: Instant, wait: Duration) -> Self {
        Self {
            step: RepeatedStep::Reading,
            due: now + wait,
        }
    }

    fn of_writing(now: Instant) -> Self {
        Self {
            step: RepeatedStep::Writing,
            due: now + TIME_BETWEEN_WRITES,
        }
    }
}

#[derive(Clone, Debug)]
struct UnansweredMessage {
    number: u64,
    message: FishMessage,
    failed_writes: usize,
    repeat: Repeat,
}

impl UnansweredMessage {
    fn numbered_values(&self) -> Vec<String> {
        let mut values = vec![self.number.to_string()];
        values.extend(self.message.clone().values());
        values
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OutgoingItem {
    Keys(Vec<u8>),
    MessageValues(Vec<String>),
    ReadMessageAgain,
}

#[derive(Default)]
pub struct Outbox {
    waiting: VecDeque<Delivery>,
    unanswered: Option<UnansweredMessage>,
    last_number: u64,
}

impl Outbox {
    pub fn add(&mut self, delivery: Delivery) {
        self.waiting.push_back(delivery);
    }

    pub fn take_next(&mut self, now: Instant) -> Option<OutgoingItem> {
        if self.unanswered.is_some() {
            return None;
        }
        match self.waiting.pop_front()? {
            Delivery::Keys(keys) => Some(OutgoingItem::Keys(keys)),
            Delivery::Message(message) => Some(self.expect_answer_to(message, now)),
        }
    }

    fn expect_answer_to(&mut self, message: FishMessage, now: Instant) -> OutgoingItem {
        self.last_number += 1;
        let wait = message.time_to_answer();
        let unanswered = UnansweredMessage {
            number: self.last_number,
            message,
            failed_writes: 0,
            repeat: Repeat::of_reading(now, wait),
        };
        let values = unanswered.numbered_values();
        self.unanswered = Some(unanswered);
        OutgoingItem::MessageValues(values)
    }

    pub fn note_answer(&mut self, number: u64) -> Option<FishMessage> {
        self.unanswered
            .take_if(|unanswered| unanswered.number == number)
            .map(|unanswered| unanswered.message)
    }

    pub fn note_failed_write(&mut self, now: Instant) -> AfterFailedWrite {
        let Some(unanswered) = &mut self.unanswered else {
            return AfterFailedWrite::GivesUp;
        };
        unanswered.failed_writes += 1;
        if unanswered.failed_writes == MOST_WRITES {
            self.unanswered = None;
            return AfterFailedWrite::GivesUp;
        }
        unanswered.repeat = Repeat::of_writing(now);
        AfterFailedWrite::WritesAgain
    }

    pub fn repeat_due(&self) -> Option<Instant> {
        self.unanswered
            .as_ref()
            .map(|unanswered| unanswered.repeat.due)
    }

    pub fn take_due_repeat(&mut self, now: Instant) -> Option<OutgoingItem> {
        let unanswered = self
            .unanswered
            .as_mut()
            .filter(|unanswered| unanswered.repeat.due <= now)?;
        let due_step = unanswered.repeat.step;
        let wait = unanswered.message.time_to_answer();
        unanswered.repeat = Repeat::of_reading(now, wait);
        Some(match due_step {
            RepeatedStep::Reading => OutgoingItem::ReadMessageAgain,
            RepeatedStep::Writing => OutgoingItem::MessageValues(unanswered.numbered_values()),
        })
    }

    pub fn is_empty(&self) -> bool {
        self.unanswered.is_none() && self.waiting.is_empty()
    }
}
