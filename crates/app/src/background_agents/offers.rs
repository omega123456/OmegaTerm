use std::collections::HashSet;

use omegaterm_engine::contract::background_agents::{BackgroundAgent, BackgroundAgentId};

use super::agent_group::{AgentGroup, GroupKey};

pub const MOST_PROJECTS_WITH_PICTURES: usize = 5;
pub const MOST_AGENTS_OPENED_BY_THEMSELVES: usize = 4;

pub type AgentIds = HashSet<BackgroundAgentId>;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ReasonToAsk {
    #[default]
    NewAgents,
    NoRoomAtTheUsualPlace,
    TooManyAtOnce,
    NotOpened,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AgentOffers {
    agents: Vec<BackgroundAgent>,
    open_in_panes: AgentIds,
    known: AgentIds,
    asked: AgentIds,
    unseen: AgentIds,
    shown_group: Option<GroupKey>,
    is_on_one_line: bool,
    reason: ReasonToAsk,
}

#[derive(Clone, Debug, PartialEq)]
pub enum OfferCard {
    ManyProjects(Vec<AgentGroup>),
    OneLine(Vec<AgentGroup>),
    Pictures {
        shown: Option<AgentGroup>,
        others: Vec<AgentGroup>,
    },
}

impl AgentOffers {
    #[must_use]
    pub fn with_agents(&self, agents: Vec<BackgroundAgent>) -> Self {
        let mut next = self.clone();
        let unknown = agents
            .iter()
            .filter(|agent| !self.known.contains(&agent.id));
        let unknown: AgentIds = unknown.map(|agent| agent.id.clone()).collect();
        next.unseen.extend(unknown.iter().cloned());
        next.known.extend(unknown);
        next.agents = agents;
        next.with_first_group_shown_after(self)
    }

    pub fn new_agents_among(&self, agents: &[BackgroundAgent]) -> AgentIds {
        agents
            .iter()
            .filter(|agent| agent.is_new && !self.known.contains(&agent.id))
            .map(|agent| agent.id.clone())
            .collect()
    }

    #[must_use]
    pub fn with_open_agents(&self, open_in_panes: AgentIds) -> Self {
        let mut next = self.clone();
        next.asked.retain(|agent| !open_in_panes.contains(agent));
        next.unseen.retain(|agent| !open_in_panes.contains(agent));
        next.open_in_panes = open_in_panes;
        next.with_first_group_shown_after(self)
    }

    fn with_first_group_shown_after(self, earlier: &Self) -> Self {
        let has_begun_to_ask = !earlier.is_asking() && self.is_asking();
        if !has_begun_to_ask {
            return self;
        }
        let first = self.asked_groups().into_iter().next();
        Self {
            shown_group: first.map(|group| group.key),
            is_on_one_line: false,
            ..self
        }
    }

    #[must_use]
    pub fn asking_about(&self, agents: &AgentIds, reason: ReasonToAsk) -> Self {
        let mut next = self.clone();
        next.asked.extend(agents.iter().cloned());
        if !self.is_asking() {
            next.reason = reason;
        }
        next.with_first_group_shown_after(self)
    }

    #[must_use]
    pub fn put_away(&self, agents: &AgentIds) -> Self {
        let mut next = self.clone();
        next.asked.retain(|agent| !agents.contains(agent));
        next.shown_group = None;
        next.reason = ReasonToAsk::default();
        next
    }

    #[must_use]
    pub fn all_put_away(&self) -> Self {
        self.put_away(&self.asked)
    }

    #[must_use]
    pub fn all_seen(&self) -> Self {
        Self {
            unseen: AgentIds::new(),
            ..self.clone()
        }
    }

    #[must_use]
    pub fn on_one_line(&self) -> Self {
        Self {
            is_on_one_line: true,
            ..self.clone()
        }
    }

    #[must_use]
    pub fn showing(&self, group: GroupKey) -> Self {
        Self {
            shown_group: Some(group),
            is_on_one_line: false,
            ..self.clone()
        }
    }

    pub fn shown_group(&self) -> Option<GroupKey> {
        let groups = self.asked_groups();
        let key = self.shown_group.as_ref()?;
        groups
            .into_iter()
            .map(|group| group.key)
            .find(|asked| asked == key)
    }

    pub const fn reason(&self) -> ReasonToAsk {
        self.reason
    }

    pub fn is_asking(&self) -> bool {
        self.waiting_agents().any(|agent| self.is_asked(agent))
    }

    pub fn shrinks_while_typing(&self) -> bool {
        !self.is_on_one_line && self.is_asking()
    }

    pub fn has_unseen(&self) -> bool {
        self.waiting_agents()
            .any(|agent| self.unseen.contains(&agent.id))
    }

    pub fn waiting_count(&self) -> usize {
        self.waiting_agents().count()
    }

    pub fn waiting_groups(&self) -> Vec<AgentGroup> {
        let mut groups = AgentGroup::all_in(self.waiting_agents());
        groups.sort_by_key(|group| !group.needs_the_person());
        groups
    }

    pub fn asked_groups(&self) -> Vec<AgentGroup> {
        AgentGroup::all_in(self.waiting_agents().filter(|agent| self.is_asked(agent)))
    }

    pub fn groups_of(&self, agents: &AgentIds) -> Vec<AgentGroup> {
        AgentGroup::all_in(
            self.waiting_agents()
                .filter(|agent| agents.contains(&agent.id)),
        )
    }

    pub fn card(&self) -> Option<OfferCard> {
        let groups = self.asked_groups();
        if groups.is_empty() {
            return None;
        }
        if self.is_on_one_line {
            return Some(OfferCard::OneLine(groups));
        }
        if groups.len() > MOST_PROJECTS_WITH_PICTURES {
            return Some(OfferCard::ManyProjects(groups));
        }
        let is_shown = |group: &AgentGroup| Some(&group.key) == self.shown_group.as_ref();
        Some(OfferCard::Pictures {
            shown: groups.iter().find(|group| is_shown(group)).cloned(),
            others: groups
                .into_iter()
                .filter(|group| !is_shown(group))
                .collect(),
        })
    }

    fn waiting_agents(&self) -> impl Iterator<Item = &BackgroundAgent> {
        self.agents
            .iter()
            .filter(|agent| !self.open_in_panes.contains(&agent.id))
    }

    fn is_asked(&self, agent: &BackgroundAgent) -> bool {
        self.asked.contains(&agent.id)
    }
}
