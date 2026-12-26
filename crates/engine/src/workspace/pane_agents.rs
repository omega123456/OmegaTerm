use crate::contract::background_agents::BackgroundAgentId;
use crate::contract::identifiers::PaneId;
use crate::contract::layout::{Layout, LayoutPane, PaneAgent, Tab};

use super::state::{NewPaneDefaults, Workspace};

pub(super) struct ResumeOrder<'panes> {
    panes: Vec<&'panes LayoutPane>,
}

impl<'panes> ResumeOrder<'panes> {
    pub(super) fn of(tabs: impl IntoIterator<Item = &'panes Tab>) -> Self {
        Self {
            panes: tabs
                .into_iter()
                .flat_map(|tab| tab.splits.panes())
                .collect(),
        }
    }

    pub(super) fn resumed_copy_of(
        &self,
        pane: &LayoutPane,
        new_panes: &NewPaneDefaults,
    ) -> LayoutPane {
        let fresh = new_panes.fresh_copy_of(pane);
        let is_folder_there = fresh.folder == pane.folder;
        let can_resume = is_folder_there && !self.is_continued_before(pane);
        LayoutPane {
            agent: pane.agent.clone().filter(|_| can_resume),
            ..fresh
        }
    }

    fn is_continued_before(&self, pane: &LayoutPane) -> bool {
        self.panes
            .iter()
            .take_while(|earlier| earlier.id != pane.id)
            .any(|earlier| earlier.has_same_conversation_as(pane))
    }
}

impl LayoutPane {
    fn has_same_conversation_as(&self, other: &Self) -> bool {
        let (Some(agent), Some(other)) = (&self.agent, &other.agent) else {
            return false;
        };
        agent.conversation.is_some()
            && agent.conversation == other.conversation
            && agent.agent == other.agent
    }
}

impl Layout {
    pub fn without_agents(&self) -> Self {
        let tabs = self.tabs.iter().map(|tab| Tab {
            splits: tab.splits.with_each_pane(&|pane| LayoutPane {
                agent: None,
                ..pane.clone()
            }),
            ..tab.clone()
        });
        Self {
            tabs: tabs.collect(),
            ..self.clone()
        }
    }
}

impl Workspace {
    pub fn shows_background_agent(&self, pane: PaneId) -> bool {
        self.background_agent_in(pane).is_some()
    }

    fn background_agent_in(&self, pane: PaneId) -> Option<BackgroundAgentId> {
        self.pane(pane)?.agent.as_ref()?.background_agent()
    }

    pub fn with_pane_agent(&self, pane: PaneId, agent: Option<PaneAgent>) -> Self {
        self.with_pane_change(pane, |pane| pane.agent = agent)
    }
}
