use std::time::{Duration, Instant};

use omegaterm_engine::terminal::drawing_pace::DrawingPace;

const fn milliseconds(count: u64) -> Duration {
    Duration::from_millis(count)
}

#[test]
fn a_change_is_drawn_after_two_quiet_milliseconds() {
    let start = Instant::now();
    let mut pace = DrawingPace::default();
    assert_eq!(pace.due(), None);
    pace.note_change(start);

    assert!(!pace.take_due_change(start + milliseconds(1)));
    assert!(pace.take_due_change(start + milliseconds(2)));
    assert!(!pace.take_due_change(start + milliseconds(3)));
}

#[test]
fn steady_changes_are_drawn_after_twelve_milliseconds() {
    let start = Instant::now();
    let mut pace = DrawingPace::default();
    for passed in 0..=12 {
        pace.note_change(start + milliseconds(passed));
    }
    assert_eq!(pace.due(), Some(start + milliseconds(12)));
}

#[test]
fn more_scrolling_and_output_cannot_postpone_a_scroll() {
    let start = Instant::now();
    let mut pace = DrawingPace::default();
    pace.note_scroll(start);
    pace.note_scroll(start + milliseconds(1));
    pace.note_change(start + milliseconds(1));

    assert_eq!(pace.due(), Some(start + milliseconds(2)));
    assert!(pace.take_due_change(start + milliseconds(2)));
    assert_eq!(pace.due(), None);

    pace.note_change(start + milliseconds(3));
    pace.note_change(start + milliseconds(4));
    assert_eq!(pace.due(), Some(start + milliseconds(6)));
}

#[test]
fn scrolling_keeps_an_earlier_deadline_for_output() {
    let start = Instant::now();
    let mut pace = DrawingPace::default();
    pace.note_change(start);
    pace.note_scroll(start + milliseconds(1));
    pace.note_change(start + milliseconds(2));

    assert!(pace.take_due_change(start + milliseconds(2)));
}
