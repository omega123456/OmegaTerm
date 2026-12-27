use std::sync::Arc;

use omegaterm_engine::contract::agents::{AgentDescription, AgentStatus};
use omegaterm_engine::contract::colours::Colour;
use omegaterm_engine::contract::identifiers::{GroupId, PaneId, TabId};
use omegaterm_engine::contract::layout::{Group, Tab};

use crate::application::pane_state::{PaneState, PaneText};
use crate::application::state::Application;
use crate::application::whereabouts::Whereabouts;
use crate::application::worktrees::shown::ShownWorktree;
use crate::window::marks::Mark;
use crate::window::picture::Picture;

use super::row_text::{tab_subtitle, time_in_status};

const SPOKEN_SEPARATOR: &str = ", ";

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum RowId {
    Group(GroupId),
    Tab(TabId),
    Pane(PaneId),
}

#[derive(Clone, Debug, PartialEq)]
pub struct PaneRow {
    pub id: PaneId,
    pub picture: Picture,
    pub whereabouts: Whereabouts,
    pub text: PaneText,
    pub spoken_title: String,
    pub spoken_place: Option<String>,
    pub project: Option<String>,
    pub mark: Mark,
    pub time: String,
    pub is_focused: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TabRow {
    pub id: TabId,
    pub name: String,
    pub picture: Picture,
    pub whereabouts: Whereabouts,
    pub worktree: Option<ShownWorktree>,
    pub agent_folder_name: Option<String>,
    pub mark: Mark,
    pub subtitle: String,
    pub agents_beside: Vec<Arc<AgentDescription>>,
    pub pane_count: usize,
    pub lists_panes: bool,
    pub is_shown: bool,
    pub panes: Vec<PaneRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GroupRow {
    pub id: GroupId,
    pub name: String,
    pub colour: Colour,
    pub is_unfolded: bool,
    pub tab_count: usize,
    pub rolled_up: Option<AgentStatus>,
    pub tabs: Vec<TabRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TabBarRows {
    pub waiting_agents: usize,
    pub groups: Vec<GroupRow>,
    pub loose_tabs: Vec<TabRow>,
}

struct RowSource<'application> {
    application: &'application Application,
    wanted_text: String,
}

impl TabBarRows {
    pub fn new(application: &Application, filter: &str) -> Self {
        let source = RowSource {
            application,
            wanted_text: filter.trim().to_lowercase(),
        };
        let groups = &application.workspace().layout().groups;
        Self {
            waiting_agents: application.waiting_agents(),
            groups: groups
                .iter()
                .filter_map(|group| source.group_row(group))
                .collect(),
            loose_tabs: source.tab_rows(None),
        }
    }

    pub const fn is_empty(&self) -> bool {
        self.groups.is_empty() && self.loose_tabs.is_empty()
    }

    pub fn ids_in_shown_order(&self) -> Vec<RowId> {
        self.groups
            .iter()
            .flat_map(GroupRow::ids)
            .chain(self.loose_tabs.iter().flat_map(TabRow::ids))
            .collect()
    }
}

impl GroupRow {
    fn ids(&self) -> Vec<RowId> {
        [RowId::Group(self.id)]
            .into_iter()
            .chain(self.tabs.iter().flat_map(TabRow::ids))
            .collect()
    }
}

impl TabRow {
    fn ids(&self) -> Vec<RowId> {
        [RowId::Tab(self.id)]
            .into_iter()
            .chain(self.panes.iter().map(|pane| RowId::Pane(pane.id)))
            .collect()
    }

    pub const fn has_several_panes(&self) -> bool {
        self.pane_count > 1
    }

    pub const fn is_busy(&self) -> bool {
        !matches!(self.mark.status, AgentStatus::Idle)
    }

    pub fn accessible_name(&self) -> String {
        let status = self.mark.status.label();
        format!("{}{SPOKEN_SEPARATOR}{status}", self.name_with_place())
    }

    pub fn name_with_place(&self) -> String {
        let worktree = self.worktree.as_ref();
        let is_place_told = self.whereabouts.is_told_by(&self.name);
        let place = (!is_place_told).then(|| self.whereabouts.full_name());
        [self.name.clone()]
            .into_iter()
            .chain(worktree.map(|worktree| worktree.spoken_beside(&self.name)))
            .chain(
                self.agent_folder_name
                    .clone()
                    .filter(|name| name != &self.name),
            )
            .chain(place)
            .collect::<Vec<String>>()
            .join(SPOKEN_SEPARATOR)
    }

    pub fn place_beside_the_name(&self) -> String {
        [self.whereabouts.full_name()]
            .into_iter()
            .chain(self.worktree.as_ref().map(ShownWorktree::spoken))
            .chain(self.agent_folder_name.clone())
            .collect::<Vec<String>>()
            .join(SPOKEN_SEPARATOR)
    }
}

impl PaneRow {
    pub fn accessible_name(&self) -> String {
        [Some(self.spoken_title.clone()), self.project.clone()]
            .into_iter()
            .flatten()
            .chain(self.spoken_place.clone())
            .chain([self.mark.status.label().into()])
            .collect::<Vec<String>>()
            .join(SPOKEN_SEPARATOR)
    }
}

impl RowSource<'_> {
    const fn is_filtering(&self) -> bool {
        !self.wanted_text.is_empty()
    }

    fn group_row(&self, group: &Group) -> Option<GroupRow> {
        let tabs = self.tab_rows(Some(group.id));
        let is_hidden_by_filter = self.is_filtering() && tabs.is_empty();
        if is_hidden_by_filter {
            return None;
        }
        let workspace = self.application.workspace();
        let is_unfolded = !group.is_folded || self.is_filtering();
        let shown_tabs = match is_unfolded {
            true => tabs,
            false => Vec::new(),
        };
        let urgent = workspace
            .most_urgent_in_group(group.id, |pane| self.application.status_of(pane))
            .map(|urgent| urgent.status)
            .filter(|status| *status != AgentStatus::Idle);
        Some(GroupRow {
            id: group.id,
            name: group.name.clone(),
            colour: group.colour,
            is_unfolded,
            tab_count: workspace.tabs_in_group(Some(group.id)).len(),
            rolled_up: urgent.filter(|_| !is_unfolded),
            tabs: shown_tabs,
        })
    }

    fn tab_rows(&self, group: Option<GroupId>) -> Vec<TabRow> {
        self.application
            .workspace()
            .tabs_in_group(group)
            .into_iter()
            .filter(|tab| self.matches(tab))
            .filter_map(|tab| self.tab_row(tab))
            .collect()
    }

    fn matches(&self, tab: &Tab) -> bool {
        let pane_texts = self
            .panes_of(tab)
            .into_iter()
            .flat_map(|pane| self.texts_of(pane));
        [tab.name.clone()]
            .into_iter()
            .chain(pane_texts)
            .any(|text| text.to_lowercase().contains(&self.wanted_text))
    }

    fn texts_of(&self, pane: &PaneState) -> Vec<String> {
        let server = pane.server.as_ref().map(ToString::to_string);
        let server_or_shell = server.unwrap_or_else(|| pane.shell.label());
        [
            pane.title(),
            pane.place(self.application.home()),
            server_or_shell,
        ]
        .into_iter()
        .chain(pane.project.clone())
        .chain(pane.worktree().cloned())
        .chain(pane.agent_worktree.as_ref().map(|place| place.name.clone()))
        .collect()
    }

    fn panes_of(&self, tab: &Tab) -> Vec<&PaneState> {
        tab.splits
            .pane_ids()
            .into_iter()
            .filter_map(|pane| self.application.pane(pane))
            .collect()
    }

    fn tab_row(&self, tab: &Tab) -> Option<TabRow> {
        let panes = self.panes_of(tab);
        let pictured = self.pictured_pane(tab, &panes)?;
        let whereabouts = Whereabouts::of(pictured);
        let picture = tab.icon.map_or_else(
            || Picture::of_pane(pictured),
            |icon| Picture::own_icon(icon, &whereabouts),
        );
        let pane_rows = Some(tab)
            .filter(|tab| tab.lists_panes && tab.splits.has_several_panes())
            .map(|tab| self.pane_rows(tab));
        let focused = self.application.pane(tab.focused_pane);
        let agent_place = focused.and_then(|pane| pane.agent_worktree.as_ref());
        let worktree = focused.and_then(PaneState::shown_worktree);
        let automatic_place = agent_place.filter(|_| tab.has_automatic_name());
        let name = automatic_place.map_or_else(|| tab.name.clone(), |place| place.name.clone());
        let agent_folder_name = agent_place
            .filter(|_| worktree.is_none())
            .map(|place| place.name.clone());
        Some(TabRow {
            id: tab.id,
            name,
            worktree,
            agent_folder_name,
            mark: self.mark_of(&panes),
            subtitle: tab_subtitle(&panes, self.application),
            agents_beside: agents_beside(&picture, &panes),
            picture,
            whereabouts,
            pane_count: tab.splits.pane_ids().len(),
            lists_panes: tab.lists_panes,
            is_shown: self.is_shown(tab),
            panes: pane_rows.unwrap_or_default(),
        })
    }

    fn mark_of(&self, panes: &[&PaneState]) -> Mark {
        panes.iter().min_by_key(|pane| pane.status()).map_or_else(
            || Mark::plain(AgentStatus::Idle),
            |pane| Mark::of(pane, self.application.arc_turn()),
        )
    }

    fn is_shown(&self, tab: &Tab) -> bool {
        self.application.workspace().layout().active_tab == Some(tab.id)
    }

    fn pane_rows(&self, tab: &Tab) -> Vec<PaneRow> {
        tab.splits
            .pane_ids()
            .into_iter()
            .filter_map(|id| {
                let pane = self.application.pane(id)?;
                Some(PaneRow {
                    id,
                    picture: Picture::of_pane(pane),
                    whereabouts: Whereabouts::of(pane),
                    text: pane.text_in_a_row(),
                    spoken_title: pane.spoken_title(),
                    spoken_place: pane.spoken_place_beside_title(),
                    project: pane.spoken_project(),
                    mark: Mark::of(pane, self.application.arc_turn()),
                    time: time_in_status(pane),
                    is_focused: self.is_shown(tab) && tab.focused_pane == id,
                })
            })
            .collect()
    }

    fn pictured_pane<'pane>(
        &'pane self,
        tab: &Tab,
        panes: &[&'pane PaneState],
    ) -> Option<&'pane PaneState> {
        let focused = self.application.pane(tab.focused_pane);
        if tab.icon.is_some() {
            return focused;
        }
        let first_with_agent = panes.iter().copied().find(|pane| pane.has_agent());
        first_with_agent.or(focused)
    }
}

fn agents_beside(picture: &Picture, panes: &[&PaneState]) -> Vec<Arc<AgentDescription>> {
    let mut beside: Vec<Arc<AgentDescription>> = Vec::new();
    for report in panes.iter().filter_map(|pane| pane.agent.as_ref()) {
        let agent = &report.agent;
        let is_beside = beside.iter().any(|known| known.id == agent.id);
        let is_shown = is_beside || picture.shows_agent(&agent.id);
        if !is_shown {
            beside.push(Arc::clone(agent));
        }
    }
    beside
}
