use std::time::{Duration, Instant};

use omegaterm_engine::command_line::outbox::{
    AfterFailedWrite, Delivery, FishMessage, Outbox, OutgoingItem,
};

fn keys(text: &str) -> Delivery {
    Delivery::Keys(text.into())
}

fn values(values: &[&str]) -> OutgoingItem {
    OutgoingItem::MessageValues(values.iter().map(|value| (*value).into()).collect())
}

#[test]
fn keys_never_overtake_a_message_that_waits() {
    let now = Instant::now();
    let mut outbox = Outbox::default();
    outbox.add(Delivery::Message(FishMessage::ReadNames));
    outbox.add(keys("a"));
    outbox.add(Delivery::Message(FishMessage::Insert("text".into())));
    outbox.add(keys("\r"));

    assert_eq!(outbox.take_next(now), Some(values(&["1", "names"])));
    assert_eq!(outbox.take_next(now), None);
    assert_eq!(outbox.note_answer(1), Some(FishMessage::ReadNames));
    assert_eq!(outbox.take_next(now), Some(OutgoingItem::Keys("a".into())));
    assert_eq!(
        outbox.take_next(now),
        Some(values(&["2", "insert", "text"]))
    );
    assert_eq!(outbox.note_answer(1), None);
    assert!(!outbox.is_empty());
    assert!(outbox.note_answer(2).is_some());
    assert_eq!(outbox.take_next(now), Some(OutgoingItem::Keys("\r".into())));
    assert!(outbox.is_empty());
}

#[test]
fn a_message_without_an_answer_is_repeated() {
    let now = Instant::now();
    let mut outbox = Outbox::default();
    assert_eq!(outbox.repeat_due(), None);
    outbox.add(Delivery::Message(FishMessage::MergeHistory));
    outbox.take_next(now);
    assert_eq!(outbox.take_due_repeat(now), None);
    let later = now + Duration::from_secs(2);
    let repeated = outbox.take_due_repeat(later);
    assert_eq!(repeated, Some(OutgoingItem::ReadMessageAgain));
    assert_eq!(outbox.take_due_repeat(later), None);
    assert!(outbox.note_answer(1).is_some());
    assert!(outbox.is_empty());
}

#[test]
fn a_message_that_was_not_written_goes_out_again_before_a_newer_prompt() {
    let now = Instant::now();
    let prompt = |text: &str| {
        Delivery::Message(FishMessage::Prompt {
            folder: "/usr".into(),
            prompt: text.into(),
        })
    };
    let mut outbox = Outbox::default();
    outbox.add(prompt("old"));
    outbox.add(keys("a"));
    let old_prompt = values(&["1", "prompt", "/usr", "old"]);
    assert_eq!(outbox.take_next(now), Some(old_prompt.clone()));

    assert_eq!(outbox.note_failed_write(now), AfterFailedWrite::WritesAgain);
    outbox.add(prompt("new"));

    assert_eq!(outbox.take_next(now), None);
    assert_eq!(outbox.take_due_repeat(now), None);
    let due = outbox.repeat_due().unwrap();
    assert_eq!(outbox.take_due_repeat(due), Some(old_prompt));
    assert!(outbox.note_answer(1).is_some());
    assert_eq!(outbox.take_next(due), Some(OutgoingItem::Keys("a".into())));
    let new_prompt = values(&["2", "prompt", "/usr", "new"]);
    assert_eq!(outbox.take_next(due), Some(new_prompt));
}
