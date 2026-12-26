use std::path::PathBuf;

use super::identifiers::PaneId;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SettingsProblem {
    pub line: Option<usize>,
    pub message: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Problem {
    ShellNotStarted { pane: PaneId, reason: String },
    HistoryNotImported { reason: String },
    DamagedLayoutKept { kept_as: PathBuf },
    SettingsNotSaved { reason: String },
    LayoutNotSaved { reason: String },
    DamagedStoredLayoutKept { kept_as: PathBuf },
    SavedLayoutNotChanged { reason: String },
    SnapshotNotKept { reason: String },
    AgentHookNotChanged { reason: String },
    AgentNotOpened { pane: PaneId },
}
