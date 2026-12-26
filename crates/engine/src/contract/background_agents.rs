use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

use super::agents::{AgentDescription, AgentId, AgentStatus};
use super::identifiers::PaneId;
use super::layout::PaneAgent;

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct BackgroundAgentId {
    pub agent: AgentId,
    pub login_folder: Option<PathBuf>,
    pub session: String,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum BackgroundStarter {
    Pane(PaneId),
    ClosedPane,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BackgroundAgent {
    pub id: BackgroundAgentId,
    pub description: Arc<AgentDescription>,
    pub attached: PaneAgent,
    pub name: String,
    pub folder: PathBuf,
    pub starter: BackgroundStarter,
    pub status: AgentStatus,
    pub started: SystemTime,
    pub is_new: bool,
}

impl PaneAgent {
    pub fn background_agent(&self) -> Option<BackgroundAgentId> {
        Some(BackgroundAgentId {
            agent: self.agent.clone(),
            login_folder: self.login_folder.clone(),
            session: self.background_session.clone()?,
        })
    }
}
