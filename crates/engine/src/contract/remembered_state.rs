use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::agent_hooks::RememberedHook;
use super::agents::AgentId;

named_choices! {
    #[derive(Default)]
    pub enum SettingsPage {
        #[default]
        General => "general",
        Look => "look",
        Prompt => "prompt",
        Keys => "keys",
        Mouse => "mouse",
        Alerts => "alerts",
    }
}

named_choices! {
    #[derive(Default)]
    pub enum WorktreeGrouping {
        #[default]
        State => "state",
        Project => "project",
    }
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct RememberedState {
    pub history_imported: bool,
    pub tips_shown: bool,
    pub notifications_declined: bool,
    pub last_settings_page: SettingsPage,
    pub worktree_grouping: WorktreeGrouping,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub agent_hooks: BTreeMap<AgentId, RememberedHook>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RememberRequest {
    HistoryImported,
    TipsShown,
    NotificationsDeclined,
    LastSettingsPage(SettingsPage),
    WorktreeGrouping(WorktreeGrouping),
}
