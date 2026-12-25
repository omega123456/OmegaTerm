use std::collections::BTreeSet;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::agents::AgentId;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HookAnswer {
    Added,
    Declined,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct RememberedHook {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answer: Option<HookAnswer>,
    pub login_folders: BTreeSet<PathBuf>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AgentHookRequest {
    Add(AgentId),
    Remove(AgentId),
    Decline(AgentId),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HookState {
    NotNeeded,
    NotOffered,
    NotAnswered,
    Declined,
    Added,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AgentHook {
    pub agent: AgentId,
    pub name: String,
    pub state: HookState,
    pub asks_for_approval: bool,
    pub has_run: bool,
    pub problem: Option<String>,
}
