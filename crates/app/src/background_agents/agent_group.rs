use std::path::PathBuf;

use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::background_agents::{
    BackgroundAgent, BackgroundAgentId, BackgroundStarter,
};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::workspace::agent_places::AgentToOpen;

use crate::application::counted::counted;

const AGENT_WORD: &str = "agent";

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum GroupKey {
    Pane(PaneId),
    ClosedPane(PathBuf),
}

impl GroupKey {
    pub fn of(agent: &BackgroundAgent) -> Self {
        match agent.starter {
            BackgroundStarter::Pane(pane) => Self::Pane(pane),
            BackgroundStarter::ClosedPane => Self::ClosedPane(agent.folder.clone()),
        }
    }

    pub const fn starter(&self) -> Option<PaneId> {
        match self {
            Self::Pane(pane) => Some(*pane),
            Self::ClosedPane(_) => None,
        }
    }

    pub fn name(&self) -> String {
        match self {
            Self::Pane(pane) => pane.to_string(),
            Self::ClosedPane(folder) => folder.display().to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AgentGroup {
    pub key: GroupKey,
    pub agents: Vec<BackgroundAgent>,
}

impl AgentGroup {
    pub fn all_in<'agents>(
        agents: impl IntoIterator<Item = &'agents BackgroundAgent>,
    ) -> Vec<Self> {
        let mut groups: Vec<Self> = Vec::new();
        for agent in agents {
            let key = GroupKey::of(agent);
            match groups.iter_mut().find(|group| group.key == key) {
                Some(group) => group.agents.push(agent.clone()),
                None => groups.push(Self::beginning_with(agent)),
            }
        }
        groups
    }

    fn beginning_with(agent: &BackgroundAgent) -> Self {
        Self {
            key: GroupKey::of(agent),
            agents: vec![agent.clone()],
        }
    }

    pub fn ids(&self) -> impl Iterator<Item = &BackgroundAgentId> {
        self.agents.iter().map(|agent| &agent.id)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.agents.iter().map(|agent| agent.name.as_str())
    }

    pub fn needs_the_person(&self) -> bool {
        self.agents
            .iter()
            .any(|agent| agent.status == AgentStatus::NeedsYou)
    }

    pub fn to_open(&self) -> Vec<AgentToOpen> {
        self.agents
            .iter()
            .map(|agent| AgentToOpen {
                agent: agent.attached.clone(),
                folder: agent.folder.clone(),
            })
            .collect()
    }

    pub fn title(&self) -> String {
        match self.agents.as_slice() {
            [agent] => format!("\"{}\" started in the background", agent.name),
            agents => format!("{} background agents started", agents.len()),
        }
    }

    pub fn short_name(&self) -> String {
        match self.agents.as_slice() {
            [agent] => format!("\"{}\"", agent.name),
            agents => counted_agents(agents.len()),
        }
    }
}

pub fn counted_agents(count: usize) -> String {
    counted(count, AGENT_WORD)
}

pub fn agents_in(groups: &[AgentGroup]) -> usize {
    groups.iter().map(|group| group.agents.len()).sum()
}
