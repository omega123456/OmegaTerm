use std::fs;
use std::io;
use std::path::PathBuf;

use crate::contract::agent_hooks::RememberedHook;
use crate::contract::agents::AgentId;
use crate::contract::remembered_state::{RememberRequest, RememberedState};
use crate::folders::PersonalFolders;

use super::replace_file::replace_file;

#[derive(Clone, Debug)]
pub struct RememberedStateFile {
    file: PathBuf,
    state: RememberedState,
}

impl RememberedStateFile {
    pub fn open(folders: &PersonalFolders) -> Self {
        let file = folders.state_file();
        let state = fs::read_to_string(&file)
            .ok()
            .and_then(|text| toml_edit::de::from_str(&text).ok())
            .unwrap_or_default();
        Self { file, state }
    }

    pub const fn state(&self) -> &RememberedState {
        &self.state
    }

    pub fn remember(&mut self, request: RememberRequest) -> io::Result<()> {
        self.keep(self.state.clone().with(request))
    }

    pub fn remember_hook(&mut self, agent: &AgentId, hook: RememberedHook) -> io::Result<()> {
        let mut state = self.state.clone();
        state.agent_hooks.insert(agent.clone(), hook);
        self.keep(state)
    }

    fn keep(&mut self, state: RememberedState) -> io::Result<()> {
        if state == self.state {
            return Ok(());
        }
        self.state = state;
        let text = toml_edit::ser::to_string(&self.state).map_err(io::Error::other)?;
        replace_file(&self.file, &text)
    }
}

impl RememberedState {
    fn with(mut self, request: RememberRequest) -> Self {
        match request {
            RememberRequest::HistoryImported => self.history_imported = true,
            RememberRequest::TipsShown => self.tips_shown = true,
            RememberRequest::NotificationsDeclined => self.notifications_declined = true,
            RememberRequest::LastSettingsPage(page) => self.last_settings_page = page,
            RememberRequest::WorktreeGrouping(grouping) => self.worktree_grouping = grouping,
        }
        self
    }
}
