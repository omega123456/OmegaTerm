use std::sync::Arc;

use omegaterm_engine::contract::agents::{AgentDescription, AgentStatus};
use omegaterm_engine::contract::colours::Colour;
use omegaterm_engine::contract::identifiers::{GroupId, PaneId, TabId};
use omegaterm_engine::contract::layout::{Group, Tab, TabIcon};

use crate::application::pane_state::PaneState;
use crate::application::state::Application;
use crate::window::marks::Mark;

use super::row_text::{tab_subtitle, time_in_status};

const SPOKEN_SEPARATOR: &str = ", ";

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum RowId {
    Group(GroupId),
    Tab(TabId),
    Pane(PaneId),
}

#[derive(Clone, Debug, PartialEq)]
pub enum TabPicture {
    Icon(TabIcon),
    Agent(Arc<AgentDescription>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct PaneRow {
    pub id: PaneId,
    pub title: String,
    pub spoken_title: String,
    pub project: Option<String>,
    pub mark: Mark,
    pub time: String,
    pub is_focused: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TabRow {
    pub id: TabId,
    pub name: String,
    pub picture: TabPicture,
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
        format!("{}, {}", self.name, self.mark.status.label())
    }
}

impl PaneRow {
    pub fn accessible_name(&self) -> String {
        [Some(self.spoken_title.as_str()), self.project.as_deref()]
            .into_iter()
            .flatten()
            .chain([self.mark.status.label()])
            .collect::<Vec<_>>()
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
            .map(|tab| self.tab_row(tab))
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
        [pane.title(), pane.place(self.application.home())]
            .into_iter()
            .chain(pane.project.clone())
            .chain(pane.server.as_ref().map(ToString::to_string))
            .collect()
    }

    fn panes_of(&self, tab: &Tab) -> Vec<&PaneState> {
        tab.splits
            .pane_ids()
            .into_iter()
            .filter_map(|pane| self.application.pane(pane))
            .collect()
    }

    fn tab_row(&self, tab: &Tab) -> TabRow {
        let panes = self.panes_of(tab);
        let pane_rows = Some(tab)
            .filter(|tab| tab.lists_panes && tab.splits.has_several_panes())
            .map(|tab| self.pane_rows(tab));
        TabRow {
            id: tab.id,
            name: tab.name.clone(),
            picture: self.picture_of(tab, &panes),
            mark: self.mark_of(&panes),
            subtitle: tab_subtitle(&panes, self.application),
            agents_beside: agents_beside(tab, &panes),
            pane_count: tab.splits.pane_ids().len(),
            lists_panes: tab.lists_panes,
            is_shown: self.is_shown(tab),
            panes: pane_rows.unwrap_or_default(),
        }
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
                    title: pane.title(),
                    spoken_title: pane.spoken_title(),
                    project: pane.project.clone(),
                    mark: Mark::of(pane, self.application.arc_turn()),
                    time: time_in_status(pane),
                    is_focused: self.is_shown(tab) && tab.focused_pane == id,
                })
            })
            .collect()
    }

    fn picture_of(&self, tab: &Tab, panes: &[&PaneState]) -> TabPicture {
        if let Some(icon) = tab.icon {
            return TabPicture::Icon(icon);
        }
        agents_in(panes).into_iter().next().map_or_else(
            || TabPicture::Icon(self.usual_icon_of(tab)),
            TabPicture::Agent,
        )
    }

    fn usual_icon_of(&self, tab: &Tab) -> TabIcon {
        let is_on_a_server = self
            .application
            .pane(tab.focused_pane)
            .is_some_and(|pane| pane.server.is_some());
        match is_on_a_server {
            true => TabIcon::Server,
            false => TabIcon::Prompt,
        }
    }
}

fn agents_beside(tab: &Tab, panes: &[&PaneState]) -> Vec<Arc<AgentDescription>> {
    if tab.icon.is_none() {
        return Vec::new();
    }
    agents_in(panes)
}

fn agents_in(panes: &[&PaneState]) -> Vec<Arc<AgentDescription>> {
    panes
        .iter()
        .filter_map(|pane| pane.agent.as_ref())
        .map(|report| Arc::clone(&report.agent))
        .collect()
}
