use std::io;
use std::path::Path;
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use crossbeam_channel::{Sender, unbounded};

use crate::contract::events::EventReceiver;
use crate::contract::problems::SettingsProblem;
use crate::contract::settings::{Settings, SettingsRequest};
use crate::folders::PersonalFolders;

use super::settings_keeper::{KeeperMessage, SettingsKeeper, SharedSettings};
use super::watching::FileWatch;

const THREAD_NAME: &str = "settings";

pub struct SettingsStore {
    current: SharedSettings,
    messages: Sender<KeeperMessage>,
    keeper: Option<JoinHandle<()>>,
    _watch: Option<FileWatch>,
}

impl SettingsStore {
    pub fn open(folders: &PersonalFolders, events: EventReceiver) -> io::Result<Self> {
        let file = folders.settings_file();
        let (messages, received) = unbounded();
        let watch = watch_for_changes(&file, messages.clone());
        let keeper = SettingsKeeper::open(file, events);
        let current = keeper.shared();
        let thread = thread::Builder::new()
            .name(THREAD_NAME.into())
            .spawn(move || keeper.run(&received))?;
        Ok(Self {
            current,
            messages,
            keeper: Some(thread),
            _watch: watch,
        })
    }

    pub fn settings(&self) -> Arc<Settings> {
        self.current.get().settings
    }

    pub fn problems(&self) -> Vec<SettingsProblem> {
        self.current.get().problems
    }

    pub fn request(&self, request: SettingsRequest) {
        let _ = self.messages.send(KeeperMessage::Request(request));
    }
}

impl Drop for SettingsStore {
    fn drop(&mut self) {
        let _ = self.messages.send(KeeperMessage::Stop);
        if let Some(keeper) = self.keeper.take() {
            let _ = keeper.join();
        }
    }
}

fn watch_for_changes(file: &Path, messages: Sender<KeeperMessage>) -> Option<FileWatch> {
    let on_change = move || {
        let _ = messages.send(KeeperMessage::FileTouched);
    };
    FileWatch::start(file, on_change)
        .inspect_err(|error| log::warn!("settings.toml can't be watched: {error}"))
        .ok()
}
