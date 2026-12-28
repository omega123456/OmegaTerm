use std::io::{self, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Once};
use std::thread;

use crossbeam_channel::{Receiver, Sender, unbounded};

const MOST_WAITING_REPLY_BYTES: usize = 64 * 1024;

pub struct ProgramInput {
    waiting: Sender<WaitingBytes>,
    reply_room: ReplyRoom,
    first_dropped_reply: Once,
}

impl ProgramInput {
    pub fn written_to(keyboard: Box<dyn Write + Send>) -> Self {
        let (waiting, next_to_write) = unbounded();
        write_in_background(keyboard, next_to_write);
        Self {
            waiting,
            reply_room: ReplyRoom::default(),
            first_dropped_reply: Once::new(),
        }
    }

    pub fn type_in(&self, bytes: impl Into<Vec<u8>>) {
        self.add(WaitingBytes {
            bytes: bytes.into(),
            taken_room: None,
        });
    }

    pub fn reply(&self, reply: impl Into<Vec<u8>>) {
        let bytes = reply.into();
        let Some(taken_room) = self.reply_room.take(bytes.len()) else {
            self.first_dropped_reply.call_once(warn_of_dropped_replies);
            return;
        };
        self.add(WaitingBytes {
            bytes,
            taken_room: Some(taken_room),
        });
    }

    fn add(&self, waiting_bytes: WaitingBytes) {
        let _ = self.waiting.send(waiting_bytes);
    }
}

struct WaitingBytes {
    bytes: Vec<u8>,
    taken_room: Option<TakenRoom>,
}

impl WaitingBytes {
    fn write_to(self, keyboard: &mut impl Write) -> io::Result<()> {
        let written = keyboard
            .write_all(&self.bytes)
            .and_then(|()| keyboard.flush());
        drop(self.taken_room);
        written
    }
}

#[derive(Default)]
struct ReplyRoom {
    waiting_reply_bytes: Arc<AtomicUsize>,
}

impl ReplyRoom {
    fn take(&self, reply_bytes: usize) -> Option<TakenRoom> {
        let with_this_reply = |waiting: usize| {
            let all_bytes = waiting.checked_add(reply_bytes)?;
            (all_bytes <= MOST_WAITING_REPLY_BYTES).then_some(all_bytes)
        };
        self.waiting_reply_bytes
            .try_update(Ordering::Relaxed, Ordering::Relaxed, with_this_reply)
            .ok()?;
        Some(TakenRoom {
            reply_bytes,
            waiting_reply_bytes: Arc::clone(&self.waiting_reply_bytes),
        })
    }
}

struct TakenRoom {
    reply_bytes: usize,
    waiting_reply_bytes: Arc<AtomicUsize>,
}

impl Drop for TakenRoom {
    fn drop(&mut self) {
        self.waiting_reply_bytes
            .fetch_sub(self.reply_bytes, Ordering::Relaxed);
    }
}

fn write_in_background(mut keyboard: Box<dyn Write + Send>, next_to_write: Receiver<WaitingBytes>) {
    thread::spawn(move || {
        while next_to_write
            .recv()
            .is_ok_and(|waiting_bytes| waiting_bytes.write_to(&mut keyboard).is_ok())
        {}
    });
}

fn warn_of_dropped_replies() {
    log::warn!("a program does not read its replies, so new ones are dropped until it reads again");
}
