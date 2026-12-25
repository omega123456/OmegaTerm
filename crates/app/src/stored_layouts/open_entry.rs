use std::collections::HashSet;
use std::path::{Path, PathBuf};

use gpui::{Context, Task};
use omegaterm_engine::contract::layout::{Layout, Tab};
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::contract::stored_layouts::StoredLayoutId;

const NETWORK_FOLDER_START: &str = r"\\";

pub struct EntryToOpen {
    pub id: StoredLayoutId,
    pub layout: Layout,
}

pub struct OpenEntry {
    pub id: StoredLayoutId,
    missing_folders: HashSet<PathBuf>,
    _search: Task<()>,
}

pub trait ShowsEntries: Sized + 'static {
    fn open_entry(&mut self) -> &mut Option<OpenEntry>;

    fn close_entry(&mut self) {
        *self.open_entry() = None;
    }

    fn switch_entry(&mut self, wanted: &EntryToOpen, cx: &mut Context<Self>) {
        let is_open = self
            .open_entry()
            .as_ref()
            .is_some_and(|open| open.id == wanted.id);
        self.close_entry();
        if !is_open {
            *self.open_entry() = Some(OpenEntry {
                id: wanted.id.clone(),
                missing_folders: HashSet::new(),
                _search: Self::search_missing_folders(&wanted.layout, cx),
            });
        }
        cx.notify();
    }

    fn search_missing_folders(layout: &Layout, cx: &Context<Self>) -> Task<()> {
        let folders = folders_on_this_computer(layout);
        let missing = cx.background_executor().spawn(async move {
            folders
                .into_iter()
                .filter(|folder| !folder.is_dir())
                .collect()
        });
        cx.spawn(async move |list, cx| {
            let missing = missing.await;
            let _ = list.update(cx, |list, cx| list.note_missing_folders(missing, cx));
        })
    }

    fn note_missing_folders(&mut self, missing: HashSet<PathBuf>, cx: &mut Context<Self>) {
        if let Some(open) = self.open_entry() {
            open.missing_folders = missing;
            cx.notify();
        }
    }
}

impl OpenEntry {
    pub fn has_missing_folder(&self, tab: &Tab) -> bool {
        tab.splits
            .panes()
            .iter()
            .any(|pane| self.missing_folders.contains(&pane.folder))
    }
}

fn folders_on_this_computer(layout: &Layout) -> Vec<PathBuf> {
    layout
        .tabs
        .iter()
        .flat_map(|tab| tab.splits.panes())
        .filter(|pane| !matches!(pane.shell, ShellId::Wsl(_)))
        .map(|pane| pane.folder.clone())
        .filter(|folder| !is_on_the_network(folder))
        .collect()
}

fn is_on_the_network(folder: &Path) -> bool {
    folder.to_string_lossy().starts_with(NETWORK_FOLDER_START)
}
