use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crossbeam_channel::{Receiver, unbounded};
use jiff::ZonedDateTime;
use jiff::civil::DateTime;
use omegaterm_engine::contract::agents::AgentId;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::layout::{Layout, PaneAgent};
use omegaterm_engine::contract::problems::Problem;
use omegaterm_engine::contract::stored_layouts::{
    LayoutsRequest, NamedLayout, SavedLayout, Snapshots, SnapshotsRequest, StoredLayoutId,
};
use omegaterm_engine::folders::PersonalFolders;
use omegaterm_engine::workspace::stored::{StoredLayouts, StoredLayoutsSetup};
use tempfile::TempDir;

use crate::workspace::support::{focused, with_named_tabs};

const LONGEST_WAIT: Duration = Duration::from_millis(1900);
const FIRST_MOMENT: DateTime = jiff::civil::datetime(2026, 12, 1, 9, 30, 0, 0);

pub struct Home {
    pub folders: PersonalFolders,
    time: Arc<Mutex<ZonedDateTime>>,
    _files: TempDir,
}

pub struct OpenStore {
    pub store: StoredLayouts,
    events: Receiver<Event>,
}

impl Home {
    pub fn new() -> Self {
        let files = TempDir::new().unwrap();
        let folders = PersonalFolders::in_home(files.path());
        folders.create().unwrap();
        let first_moment = FIRST_MOMENT.in_tz("UTC").unwrap();
        Self {
            folders,
            time: Arc::new(Mutex::new(first_moment)),
            _files: files,
        }
    }

    pub fn wait(&self, hours: i64) {
        let mut time = self.time.lock().unwrap();
        *time = time.checked_add(jiff::Span::new().hours(hours)).unwrap();
    }

    pub fn open(&self) -> OpenStore {
        let (sender, events) = unbounded();
        let time = Arc::clone(&self.time);
        let store = StoredLayouts::open(StoredLayoutsSetup {
            folders: self.folders.clone(),
            clock: Arc::new(move || time.lock().unwrap().clone()),
            events: Arc::new(move |event| {
                let _ = sender.send(event);
            }),
        })
        .unwrap();
        OpenStore { store, events }
    }
}

impl OpenStore {
    pub fn layouts(&self) -> Vec<SavedLayout> {
        self.first_event(|event| match event {
            Event::LayoutsChanged(layouts) => Some(layouts),
            _ => None,
        })
    }

    pub fn snapshots(&self) -> Snapshots {
        self.first_event(|event| match event {
            Event::SnapshotsChanged(snapshots) => Some(snapshots),
            _ => None,
        })
    }

    pub fn problem(&self) -> Problem {
        self.first_event(|event| match event {
            Event::ProblemFound(problem) => Some(problem),
            _ => None,
        })
    }

    pub fn started(self) -> Self {
        self.snapshots();
        self
    }

    pub fn layouts_after(&self, request: LayoutsRequest) -> Vec<SavedLayout> {
        self.store.change_layouts(request);
        self.layouts()
    }

    pub fn snapshots_after(&self, request: SnapshotsRequest) -> Snapshots {
        self.store.change_snapshots(request);
        self.snapshots()
    }

    pub fn has_no_event_after_closing(self) -> bool {
        drop(self.store);
        self.events.is_empty()
    }

    fn first_event<Content>(&self, wanted: impl Fn(Event) -> Option<Content>) -> Content {
        std::iter::repeat_with(|| self.events.recv_timeout(LONGEST_WAIT).unwrap())
            .find_map(wanted)
            .unwrap()
    }
}

pub fn layout_called(name: &str) -> Layout {
    with_named_tabs(&[name]).layout().clone()
}

pub fn layout_with_an_agent() -> Layout {
    let workspace = with_named_tabs(&["agent"]);
    let agent = PaneAgent {
        agent: AgentId("claude".into()),
        launcher: "claude-personal".into(),
        conversation: Some("one".into()),
        login_folder: None,
        background_session: None,
    };
    workspace
        .with_pane_agent(focused(&workspace), Some(agent))
        .layout()
        .clone()
}

pub fn has_an_agent(layout: &Layout) -> bool {
    layout
        .tabs
        .iter()
        .flat_map(|tab| tab.splits.panes())
        .any(|pane| pane.agent.is_some())
}

pub fn id(name: &str) -> StoredLayoutId {
    StoredLayoutId::from_file_name(name)
}

pub fn save(name: &str) -> LayoutsRequest {
    LayoutsRequest::Save(NamedLayout {
        id: id(name),
        name: name.into(),
        layout: layout_called(name),
    })
}

pub fn file_count(folder: &Path) -> usize {
    fs::read_dir(folder).unwrap().count()
}
