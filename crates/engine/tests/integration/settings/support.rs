use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, unbounded};
use omegaterm_engine::contract::events::{Event, EventReceiver};
use omegaterm_engine::contract::settings::{SettingChange, Settings, SettingsRequest};
use omegaterm_engine::folders::PersonalFolders;
use omegaterm_engine::settings::reading::{ReadSettings, read_settings};
use omegaterm_engine::settings::store::SettingsStore;
use omegaterm_engine::settings::unreadable_lines::ReadableText;
use tempfile::TempDir;

const LONGEST_WAIT: Duration = Duration::from_millis(1900);
const PAUSE_BETWEEN_LOOKS: Duration = Duration::from_millis(5);

pub struct Home {
    pub folders: PersonalFolders,
    _files: TempDir,
}

impl Home {
    pub fn new() -> Self {
        let files = TempDir::new().unwrap();
        let folders = PersonalFolders::in_home(files.path());
        folders.create().unwrap();
        Self {
            folders,
            _files: files,
        }
    }

    pub fn with_settings(text: &str) -> Self {
        let home = Self::new();
        fs::write(home.settings_file(), text).unwrap();
        home
    }

    pub fn settings_file(&self) -> PathBuf {
        self.folders.settings_file()
    }

    pub fn settings_text(&self) -> String {
        fs::read_to_string(self.settings_file()).unwrap()
    }

    pub fn open_store(&self) -> OpenStore {
        let (sender, events) = unbounded();
        let receiver: EventReceiver = Arc::new(move |event| sender.send(event).unwrap());
        OpenStore {
            store: SettingsStore::open(&self.folders, receiver).unwrap(),
            events,
        }
    }

    pub fn text_after_request(&self, request: SettingsRequest) -> String {
        let open = self.open_store();
        open.store.request(request);
        drop(open);
        self.settings_text()
    }
}

pub struct OpenStore {
    pub store: SettingsStore,
    pub events: Receiver<Event>,
}

impl OpenStore {
    pub fn change(&self, change: SettingChange) {
        self.store.request(SettingsRequest::Change(change));
    }

    pub fn wait_for(&self, is_awaited: impl Fn(&Event) -> bool) -> Vec<Event> {
        let deadline = Instant::now() + LONGEST_WAIT;
        let mut seen = Vec::new();
        while !seen.last().is_some_and(&is_awaited) {
            let event = self.events.recv_deadline(deadline);
            seen.push(event.unwrap_or_else(|_| panic!("only these events arrived: {seen:?}")));
        }
        seen
    }

    pub fn wait_for_settings(&self, is_awaited: impl Fn(&Settings) -> bool) -> Vec<Event> {
        self.wait_for(|event| match event {
            Event::SettingsChanged(settings) => is_awaited(settings),
            _ => false,
        })
    }
}

pub fn wait_until(is_true: impl Fn() -> bool) {
    let deadline = Instant::now() + LONGEST_WAIT;
    while !is_true() {
        assert!(Instant::now() < deadline, "the condition never became true");
        thread::sleep(PAUSE_BETWEEN_LOOKS);
    }
}

pub fn read(text: &str) -> ReadSettings {
    read_after(text, &Settings::default())
}

pub fn read_after(text: &str, last_working: &Settings) -> ReadSettings {
    read_settings(&ReadableText::of(text).unwrap(), last_working)
}

pub fn has_same_number(one: f64, other: f64) -> bool {
    (one - other).abs() < f64::EPSILON
}
