use std::path::PathBuf;

use crate::contract::identifiers::PaneId;
use crate::contract::layout::{Layout, LayoutPane, Tab};

use super::state::can_start_in;

impl Layout {
    pub fn missing_folders(&self) -> Vec<PathBuf> {
        self.tabs.iter().flat_map(Tab::missing_folders).collect()
    }
}

impl Tab {
    pub(super) fn missing_folders(&self) -> Vec<PathBuf> {
        let panes = self.splits.panes();
        panes.into_iter().filter_map(missing_folder).collect()
    }

    pub(super) fn missing_folder_of(&self, pane: PaneId) -> Option<PathBuf> {
        missing_folder(self.splits.pane(pane)?)
    }
}

fn missing_folder(pane: &LayoutPane) -> Option<PathBuf> {
    let is_missing = !can_start_in(&pane.shell, &pane.folder);
    is_missing.then(|| pane.folder.clone())
}
