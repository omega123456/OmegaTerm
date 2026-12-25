use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use crossbeam_channel::{Receiver, Sender, unbounded};
use jiff::ZonedDateTime;

use crate::contract::events::{Event, EventReceiver};
use crate::contract::layout::Layout;
use crate::contract::problems::Problem;
use crate::contract::stored_layouts::{LayoutsRequest, SnapshotsRequest};
use crate::folders::PersonalFolders;

use super::saved_layouts::SavedLayoutShelf;
use super::snapshots::SnapshotShelf;

const THREAD_NAME: &str = "stored layouts";

pub type Clock = Arc<dyn Fn() -> ZonedDateTime + Send + Sync>;

pub struct StoredLayoutsSetup {
    pub folders: PersonalFolders,
    pub clock: Clock,
    pub events: EventReceiver,
}

pub struct StoredLayouts {
    messages: Option<Sender<Message>>,
    keeper: Option<JoinHandle<()>>,
}

enum Message {
    Layouts(LayoutsRequest),
    Snapshots(SnapshotsRequest),
    EarlierLayout(Layout),
}

pub fn local_clock() -> Clock {
    Arc::new(ZonedDateTime::now)
}

impl StoredLayouts {
    pub fn open(setup: StoredLayoutsSetup) -> io::Result<Self> {
        let (messages, received) = unbounded();
        let thread = thread::Builder::new()
            .name(THREAD_NAME.into())
            .spawn(move || Keeper::open(setup).run(&received))?;
        Ok(Self {
            messages: Some(messages),
            keeper: Some(thread),
        })
    }

    pub fn change_layouts(&self, request: LayoutsRequest) {
        self.tell(Message::Layouts(request));
    }

    pub fn change_snapshots(&self, request: SnapshotsRequest) {
        self.tell(Message::Snapshots(request));
    }

    pub fn receiver_of_earlier_layouts(&self) -> Box<dyn Fn(&Layout) + Send> {
        let messages = self.messages.clone();
        Box::new(move |layout| tell(messages.as_ref(), Message::EarlierLayout(layout.clone())))
    }

    fn tell(&self, message: Message) {
        tell(self.messages.as_ref(), message);
    }
}

fn tell(messages: Option<&Sender<Message>>, message: Message) {
    if let Some(messages) = messages {
        let _ = messages.send(message);
    }
}

impl Drop for StoredLayouts {
    fn drop(&mut self) {
        self.messages = None;
        if let Some(keeper) = self.keeper.take() {
            let _ = keeper.join();
        }
    }
}

struct Keeper {
    clock: Clock,
    events: EventReceiver,
    layouts: SavedLayoutShelf,
    snapshots: SnapshotShelf,
}

impl Keeper {
    fn open(setup: StoredLayoutsSetup) -> Self {
        let layouts = SavedLayoutShelf::open(setup.folders.saved_layouts());
        let snapshots = SnapshotShelf::open(&setup.folders);
        let keeper = Self {
            clock: setup.clock,
            events: setup.events,
            layouts: layouts.shelf,
            snapshots: snapshots.shelf,
        };
        keeper.report_damaged([layouts.damaged, snapshots.damaged].concat());
        keeper.report_layouts();
        keeper.report_snapshots();
        keeper
    }

    fn run(mut self, messages: &Receiver<Message>) {
        for message in messages {
            match message {
                Message::Layouts(request) => self.change_layouts(request),
                Message::Snapshots(request) => self.change_snapshots(request),
                Message::EarlierLayout(layout) => self.take_daily_snapshot(layout),
            }
        }
    }

    fn change_layouts(&mut self, request: LayoutsRequest) {
        let now = (self.clock)().timestamp();
        if let Err(error) = self.layouts.change(request, now) {
            let reason = error.to_string();
            self.report(Problem::SavedLayoutNotChanged { reason });
        }
        self.report_layouts();
    }

    fn change_snapshots(&mut self, request: SnapshotsRequest) {
        let now = (self.clock)().datetime();
        let changed = self.snapshots.change(request, now);
        self.report_snapshots_after(changed);
    }

    fn take_daily_snapshot(&mut self, layout: Layout) {
        let now = (self.clock)().datetime();
        if self.snapshots.wants_daily(&layout, now) {
            let taken = self.snapshots.take_daily(layout, now);
            self.report_snapshots_after(taken);
        }
    }

    fn report_snapshots_after(&self, change: io::Result<()>) {
        if let Err(error) = change {
            let reason = error.to_string();
            self.report(Problem::SnapshotNotKept { reason });
        }
        self.report_snapshots();
    }

    fn report_damaged(&self, damaged: Vec<PathBuf>) {
        for kept_as in damaged {
            self.report(Problem::DamagedStoredLayoutKept { kept_as });
        }
    }

    fn report(&self, problem: Problem) {
        (self.events)(Event::ProblemFound(problem));
    }

    fn report_layouts(&self) {
        (self.events)(Event::LayoutsChanged(self.layouts.layouts().to_vec()));
    }

    fn report_snapshots(&self) {
        (self.events)(Event::SnapshotsChanged(self.snapshots.snapshots()));
    }
}
