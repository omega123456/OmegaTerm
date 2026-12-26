use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use futures::StreamExt as _;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use omegaterm_engine::contract::events::{Event, EventReceiver, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;

const MOST_EVENTS_AT_ONCE: usize = 256;

#[derive(Debug, Default)]
pub struct WaitingEvents {
    events: VecDeque<Event>,
}

impl WaitingEvents {
    pub fn add(&mut self, event: Event) {
        if let Some(older_screen) = self.screen_made_old_by(&event) {
            *older_screen = event;
            return;
        }
        self.events.push_back(event);
    }

    fn screen_made_old_by(&mut self, event: &Event) -> Option<&mut Event> {
        let pane = pane_of_screen(event)?;
        self.events
            .iter_mut()
            .rev()
            .find(|waiting| pane_of(waiting) == Some(pane))
            .filter(|latest_of_pane| pane_of_screen(latest_of_pane).is_some())
    }

    pub fn take_batch(&mut self) -> Vec<Event> {
        let batch_size = self.events.len().min(MOST_EVENTS_AT_ONCE);
        self.events.drain(..batch_size).collect()
    }

    fn is_empty(&self) -> bool {
        self.events.is_empty()
    }
}

#[derive(Clone, Default)]
struct SharedEvents(Arc<Mutex<WaitingEvents>>);

impl SharedEvents {
    fn lock(&self) -> MutexGuard<'_, WaitingEvents> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn add_and_tell_if_first(&self, event: Event) -> bool {
        let mut waiting = self.lock();
        let is_first = waiting.is_empty();
        waiting.add(event);
        is_first
    }
}

pub struct EventQueue {
    pub send_event: EventReceiver,
    pub arriving: ArrivingEvents,
}

impl EventQueue {
    pub fn open() -> Self {
        let waiting = SharedEvents::default();
        let (wake_up, wake_ups) = unbounded();
        let sender = EventSender {
            waiting: waiting.clone(),
            wake_up,
        };
        Self {
            send_event: Arc::new(move |event| sender.send(event)),
            arriving: ArrivingEvents { waiting, wake_ups },
        }
    }
}

struct EventSender {
    waiting: SharedEvents,
    wake_up: UnboundedSender<()>,
}

impl EventSender {
    fn send(&self, event: Event) {
        if self.wake_up.is_closed() {
            return;
        }
        let was_empty = self.waiting.add_and_tell_if_first(event);
        if was_empty {
            let _ = self.wake_up.unbounded_send(());
        }
    }
}

pub struct ArrivingEvents {
    waiting: SharedEvents,
    wake_ups: UnboundedReceiver<()>,
}

impl ArrivingEvents {
    pub async fn next_batch(&mut self) -> Option<Vec<Event>> {
        let mut batch = self.waiting.lock().take_batch();
        while batch.is_empty() {
            self.wake_ups.next().await?;
            batch = self.waiting.lock().take_batch();
        }
        Some(batch)
    }
}

const fn pane_of(event: &Event) -> Option<PaneId> {
    match event {
        Event::Pane { pane, .. } => Some(*pane),
        _ => None,
    }
}

const fn pane_of_screen(event: &Event) -> Option<PaneId> {
    match event {
        Event::Pane {
            pane,
            event: PaneEvent::ScreenChanged(_),
        } => Some(*pane),
        _ => None,
    }
}
