use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::agents::conversations::is_usable;

const ATTENDED: &str = "1";

pub struct ClaudeSession {
    program: u32,
    session: String,
}

impl ClaudeSession {
    pub fn from_environment(variable: impl Fn(&str) -> Option<String>) -> Option<Self> {
        let attended = variable("CLAUDE_CODE_SESSION_ATTENDED")?;
        if attended != ATTENDED {
            return None;
        }
        Some(Self {
            program: variable("CLAUDE_PID")?.parse().ok()?,
            session: variable("CLAUDE_CODE_SESSION_ID")?,
        })
    }

    pub(super) fn folder_for(&self, program: u32, input: impl Read) -> Option<PathBuf> {
        if self.program != program {
            return None;
        }
        let event: FolderEvent = serde_json::from_reader(input).ok()?;
        let is_main_session = event.agent_id.is_none() && event.session_id == self.session;
        if !is_main_session || !is_usable(&event.session_id) {
            return None;
        }
        let agrees = event.destination()? == event.cwd;
        agrees.then_some(event.cwd)
    }
}

#[derive(Deserialize)]
struct FolderEvent {
    session_id: String,
    agent_id: Option<String>,
    cwd: PathBuf,
    hook_event_name: EventName,
    new_cwd: Option<PathBuf>,
    tool_name: Option<WorktreeTool>,
    tool_response: Option<WorktreeResult>,
}

#[derive(Deserialize)]
enum EventName {
    SessionStart,
    CwdChanged,
    PostToolUse,
}

#[derive(Deserialize)]
enum WorktreeTool {
    EnterWorktree,
    ExitWorktree,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WorktreeResult {
    worktree_path: Option<PathBuf>,
    restored_cwd: Option<PathBuf>,
}

impl FolderEvent {
    fn destination(&self) -> Option<&Path> {
        match self.hook_event_name {
            EventName::SessionStart => Some(&self.cwd),
            EventName::CwdChanged => self.new_cwd.as_deref(),
            EventName::PostToolUse => self.tool_destination(),
        }
    }

    fn tool_destination(&self) -> Option<&Path> {
        let result = self.tool_response.as_ref()?;
        match self.tool_name.as_ref()? {
            WorktreeTool::EnterWorktree => result.worktree_path.as_deref(),
            WorktreeTool::ExitWorktree => result.restored_cwd.as_deref(),
        }
    }
}
