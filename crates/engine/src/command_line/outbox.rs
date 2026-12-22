use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::completions::TypedText;
use crate::shells::posix_paths::path_for_fish;

const TIME_TO_ANSWER: Duration = Duration::from_secs(1);

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FishMessage {
    Prompt { folder: PathBuf, prompt: String },
    Edit(TypedText),
    Insert(String),
    Remember(String),
    ReadNames,
    MergeHistory,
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
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Delivery {
    Keys(Vec<u8>),
    Message(FishMessage),
}

#[derive(Clone, Debug)]
struct UnansweredMessage {
    number: u64,
    message: FishMessage,
    repeat_at: Instant,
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
        let unanswered = UnansweredMessage {
            number: self.last_number,
            message,
            repeat_at: now + TIME_TO_ANSWER,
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

    pub fn give_up_on_answer(&mut self) {
        self.unanswered = None;
    }

    pub fn repeat_due(&self) -> Option<Instant> {
        self.unanswered
            .as_ref()
            .map(|unanswered| unanswered.repeat_at)
    }

    pub fn take_due_repeat(&mut self, now: Instant) -> bool {
        let due = self
            .unanswered
            .as_mut()
            .filter(|unanswered| unanswered.repeat_at <= now);
        let Some(unanswered) = due else {
            return false;
        };
        unanswered.repeat_at = now + TIME_TO_ANSWER;
        true
    }

    pub fn is_empty(&self) -> bool {
        self.unanswered.is_none() && self.waiting.is_empty()
    }
}
