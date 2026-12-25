use std::io;
use std::sync::{Arc, Mutex, PoisonError};

use crate::contract::events::{Event, EventReceiver};
use crate::contract::layout::Layout;
use crate::contract::problems::SettingsProblem;
use crate::contract::remembered_state::{RememberRequest, RememberedState};
use crate::contract::settings::{Settings, SettingsRequest};
use crate::contract::stored_layouts::{LayoutsRequest, SnapshotsRequest};
use crate::folders::PersonalFolders;
use crate::settings::remembered_state_file::RememberedStateFile;
use crate::settings::store::SettingsStore;
use crate::workspace::layout_file::{LayoutListeners, LayoutStore};
use crate::workspace::stored::{StoredLayouts, StoredLayoutsSetup, local_clock};

#[derive(Clone, Debug, PartialEq)]
pub struct SavedState {
    pub settings: Arc<Settings>,
    pub settings_problems: Vec<SettingsProblem>,
    pub layout: Layout,
    pub remembered: RememberedState,
}

pub(super) struct SavedFiles {
    settings: SettingsStore,
    layout: LayoutStore,
    stored_layouts: StoredLayouts,
    remembered: Arc<Mutex<RememberedStateFile>>,
    send_event: EventReceiver,
}

pub(super) struct OpenedFiles {
    pub files: SavedFiles,
    pub state: SavedState,
}

impl SavedFiles {
    pub fn open(folders: &PersonalFolders, send_event: EventReceiver) -> io::Result<OpenedFiles> {
        let settings = SettingsStore::open(folders, Arc::clone(&send_event))?;
        let stored_layouts = StoredLayouts::open(StoredLayoutsSetup {
            folders: folders.clone(),
            clock: local_clock(),
            events: Arc::clone(&send_event),
        })?;
        let listeners = LayoutListeners {
            events: Arc::clone(&send_event),
            earlier_layouts: stored_layouts.receiver_of_earlier_layouts(),
        };
        let layout = LayoutStore::open(folders, listeners)?;
        let remembered = RememberedStateFile::open(folders);
        let state = SavedState {
            settings: settings.settings(),
            settings_problems: settings.problems(),
            layout: layout.layout,
            remembered: remembered.state().clone(),
        };
        let files = Self {
            settings,
            layout: layout.store,
            stored_layouts,
            remembered: Arc::new(Mutex::new(remembered)),
            send_event,
        };
        Ok(OpenedFiles { files, state })
    }

    pub fn remembered(&self) -> Arc<Mutex<RememberedStateFile>> {
        Arc::clone(&self.remembered)
    }

    pub fn change_settings(&self, request: SettingsRequest) {
        self.settings.request(request);
    }

    pub fn save_layout(&self, layout: Layout) {
        self.layout.save(layout);
    }

    pub fn change_saved_layouts(&self, request: LayoutsRequest) {
        self.stored_layouts.change_layouts(request);
    }

    pub fn change_snapshots(&self, request: SnapshotsRequest) {
        self.stored_layouts.change_snapshots(request);
    }

    pub fn remember(&self, request: RememberRequest) {
        let mut remembered = self
            .remembered
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Err(error) = remembered.remember(request) {
            log::warn!("state.toml can't be saved: {error}");
        }
        (self.send_event)(Event::RememberedStateChanged(remembered.state().clone()));
    }
}
