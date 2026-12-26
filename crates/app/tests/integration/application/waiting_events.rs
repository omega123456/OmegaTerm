use std::sync::Arc;
use std::thread;

use futures::FutureExt as _;
use futures::executor::block_on;
use omegaterm_app::application::waiting_events::{ArrivingEvents, EventQueue, WaitingEvents};
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::snapshot::{PaneSnapshot, ScrollPosition};

const FIRST: PaneId = PaneId::from_number(1);
const SECOND: PaneId = PaneId::from_number(2);
const MORE_THAN_ONE_BATCH: usize = 1000;

fn screen(pane: PaneId, total_lines: usize) -> Event {
    let snapshot = PaneSnapshot {
        scroll: ScrollPosition {
            total_lines,
            lines_below: 0,
        },
        ..PaneSnapshot::default()
    };
    Event::Pane {
        pane,
        event: PaneEvent::ScreenChanged(Arc::new(snapshot)),
    }
}

const fn bell(pane: PaneId) -> Event {
    Event::Pane {
        pane,
        event: PaneEvent::BellRang,
    }
}

const fn imported(entries: usize) -> Event {
    Event::HistoryImported { entries }
}

fn waiting_after(events: impl IntoIterator<Item = Event>) -> Vec<Event> {
    let mut waiting = WaitingEvents::default();
    for event in events {
        waiting.add(event);
    }
    waiting.take_batch()
}

fn all_arriving(mut arriving: ArrivingEvents) -> Vec<Event> {
    let mut received = Vec::new();
    while let Some(batch) = block_on(arriving.next_batch()) {
        received.extend(batch);
    }
    received
}

#[test]
fn a_new_screen_replaces_the_one_that_still_waits() {
    let waiting = waiting_after([screen(FIRST, 1), screen(FIRST, 2), screen(FIRST, 3)]);
    assert_eq!(waiting, [screen(FIRST, 3)]);
}

#[test]
fn a_screen_never_moves_past_another_event_of_its_pane() {
    let events = [
        screen(FIRST, 1),
        bell(FIRST),
        screen(FIRST, 2),
        bell(FIRST),
        bell(FIRST),
    ];
    assert_eq!(waiting_after(events.clone()), events);
}

#[test]
fn panes_keep_their_own_screens() {
    let waiting = waiting_after([
        screen(FIRST, 1),
        screen(SECOND, 10),
        bell(SECOND),
        imported(1),
        imported(1),
        screen(FIRST, 2),
        screen(SECOND, 20),
    ]);
    let expected = [
        screen(FIRST, 2),
        screen(SECOND, 10),
        bell(SECOND),
        imported(1),
        imported(1),
        screen(SECOND, 20),
    ];
    assert_eq!(waiting, expected);
}

#[test]
fn a_screen_that_was_taken_is_not_replaced() {
    let mut waiting = WaitingEvents::default();
    waiting.add(screen(FIRST, 1));
    assert_eq!(waiting.take_batch(), [screen(FIRST, 1)]);
    waiting.add(screen(FIRST, 2));
    assert_eq!(waiting.take_batch(), [screen(FIRST, 2)]);
}

#[test]
fn the_receiver_sleeps_while_nothing_waits_and_wakes_for_each_new_event() {
    let EventQueue {
        send_event,
        mut arriving,
    } = EventQueue::open();
    for entries in 0..3 {
        assert_eq!(arriving.next_batch().now_or_never(), None);
        send_event(imported(entries));
        let batch = arriving.next_batch().now_or_never().flatten();
        assert_eq!(batch, Some(vec![imported(entries)]));
    }
}

#[test]
fn events_that_wait_when_the_last_sender_goes_still_arrive() {
    let EventQueue {
        send_event,
        arriving,
    } = EventQueue::open();
    let sent: Vec<Event> = (0..MORE_THAN_ONE_BATCH).map(imported).collect();
    sent.iter().cloned().for_each(&*send_event);
    drop(send_event);
    assert_eq!(all_arriving(arriving), sent);
}

#[test]
fn every_event_of_several_threads_arrives_and_then_the_receiver_ends() {
    let EventQueue {
        send_event,
        arriving,
    } = EventQueue::open();
    let senders = [FIRST, SECOND].map(|pane| {
        let send_event = Arc::clone(&send_event);
        thread::spawn(move || (0..MORE_THAN_ONE_BATCH).for_each(|_| send_event(bell(pane))))
    });
    drop(send_event);
    let received = all_arriving(arriving);
    for sender in senders {
        sender.join().unwrap();
    }
    for pane in [FIRST, SECOND] {
        let rings = received.iter().filter(|event| **event == bell(pane));
        assert_eq!(rings.count(), MORE_THAN_ONE_BATCH);
    }
}
