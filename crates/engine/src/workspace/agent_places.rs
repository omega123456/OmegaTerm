use std::path::PathBuf;

use crate::contract::background_agents::AgentPlace;
use crate::contract::identifiers::{GroupId, PaneId, TabId};
use crate::contract::layout::{LayoutPane, PaneAgent, SplitDirection, SplitTree, Tab};
use crate::contract::shells::{PaneLaunch, Platform, ShellId};

use super::panes::RearrangedTab;
use super::split_tree::{Edge, Neighbour};
use super::state::{Workspace, WorkspaceStep};
use super::tab_room::TabRoom;

const MOST_AGENTS_SIDE_BY_SIDE: usize = 3;

#[derive(Clone, Debug, PartialEq)]
pub struct AgentToOpen {
    pub agent: PaneAgent,
    pub folder: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AgentPlacement {
    pub place: AgentPlace,
    pub starter: Option<PaneId>,
    pub room: TabRoom,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OpenedAgents {
    pub step: WorkspaceStep,
    pub panes: Vec<PaneId>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AgentPreview {
    pub splits: SplitTree,
    pub added: Vec<PaneId>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlaceInTab {
    Across(Edge),
    BesideStarter(Edge),
}

impl AgentPlace {
    pub const ACROSS_THE_TAB: [Self; 4] = [
        Self::BottomOfTab,
        Self::RightOfTab,
        Self::TopOfTab,
        Self::LeftOfTab,
    ];
    pub const BESIDE_THE_STARTER: [Self; 4] = [
        Self::BelowStarter,
        Self::RightOfStarter,
        Self::AboveStarter,
        Self::LeftOfStarter,
    ];

    pub const fn in_tab(self) -> Option<PlaceInTab> {
        match self {
            Self::BottomOfTab => Some(PlaceInTab::Across(Edge::Bottom)),
            Self::RightOfTab => Some(PlaceInTab::Across(Edge::Right)),
            Self::TopOfTab => Some(PlaceInTab::Across(Edge::Top)),
            Self::LeftOfTab => Some(PlaceInTab::Across(Edge::Left)),
            Self::BelowStarter => Some(PlaceInTab::BesideStarter(Edge::Bottom)),
            Self::RightOfStarter => Some(PlaceInTab::BesideStarter(Edge::Right)),
            Self::AboveStarter => Some(PlaceInTab::BesideStarter(Edge::Top)),
            Self::LeftOfStarter => Some(PlaceInTab::BesideStarter(Edge::Left)),
            Self::NewTab => None,
        }
    }
}

impl PlaceInTab {
    const fn edge(self) -> Edge {
        match self {
            Self::Across(edge) | Self::BesideStarter(edge) => edge,
        }
    }
}

struct AgentsInTab {
    starter: PaneId,
    place: PlaceInTab,
    room: TabRoom,
}

impl Workspace {
    pub fn open_agents(
        &self,
        agents: &[AgentToOpen],
        placement: AgentPlacement,
    ) -> Option<OpenedAgents> {
        let added = self.panes_for(agents, placement.starter);
        if added.is_empty() {
            return None;
        }
        let Some(place) = placement.place.in_tab() else {
            return Some(self.open_agents_in_tabs(added, placement));
        };
        let wanted = AgentsInTab {
            starter: placement.starter?,
            place,
            room: placement.room,
        };
        self.open_agents_in_tab(&added, &wanted)
    }

    pub fn preview_of_agents(
        &self,
        count: usize,
        placement: AgentPlacement,
    ) -> Option<AgentPreview> {
        let shell = self.default_shell();
        let added: Vec<LayoutPane> = (0..count)
            .map(|_| LayoutPane {
                id: PaneId::unique(),
                shell: shell.clone(),
                folder: PathBuf::new(),
                agent: None,
            })
            .collect();
        let splits = match placement.place.in_tab() {
            None => grid_of(&added)?,
            Some(place) => {
                let wanted = AgentsInTab {
                    starter: placement.starter?,
                    place,
                    room: placement.room,
                };
                self.tab_with_agents(&added, &wanted)?.splits
            }
        };
        Some(AgentPreview {
            splits,
            added: added.iter().map(|pane| pane.id).collect(),
        })
    }

    fn panes_for(&self, agents: &[AgentToOpen], starter: Option<PaneId>) -> Vec<LayoutPane> {
        let starting_pane = starter.and_then(|starter| self.pane(starter));
        let shell = starting_pane.map_or_else(|| self.default_shell(), |pane| &pane.shell);
        let shell = shell_on_this_computer(shell);
        agents
            .iter()
            .map(|agent| LayoutPane {
                agent: Some(agent.agent.clone()),
                ..self.new_panes.fresh_pane(&shell, &agent.folder)
            })
            .collect()
    }

    fn open_agents_in_tab(
        &self,
        added: &[LayoutPane],
        wanted: &AgentsInTab,
    ) -> Option<OpenedAgents> {
        let rearranged = self.tab_with_agents(added, wanted)?;
        let next = self.with_tab_change(rearranged.tab, |tab| {
            tab.splits = rearranged.splits;
            tab.zoomed_pane = None;
        });
        Some(OpenedAgents {
            step: WorkspaceStep {
                panes_to_start: added.iter().map(launch_now).collect(),
                ..next.into()
            },
            panes: added.iter().map(|pane| pane.id).collect(),
        })
    }

    fn tab_with_agents(&self, added: &[LayoutPane], wanted: &AgentsInTab) -> Option<RearrangedTab> {
        let edge = wanted.place.edge();
        let area = SplitTree::in_equal_parts(across(edge.direction()), leaves_of(added))?;
        let tab = self.tab_holding(wanted.starter)?;
        let splits = match wanted.place {
            PlaceInTab::Across(edge) => tab.splits.with_panes_at(edge, &area),
            PlaceInTab::BesideStarter(edge) => {
                let neighbour = Neighbour {
                    pane: wanted.starter,
                    edge,
                };
                tab.splits.with_panes_beside(neighbour, &area)
            }
        };
        let rearranged = RearrangedTab {
            tab: tab.id,
            splits,
            room: wanted.room,
        };
        let all_panes = rearranged.splits.pane_ids();
        self.accepts(&rearranged, all_panes).then_some(rearranged)
    }

    fn open_agents_in_tabs(
        &self,
        added: Vec<LayoutPane>,
        placement: AgentPlacement,
    ) -> OpenedAgents {
        let starting_tab = placement
            .starter
            .and_then(|starter| self.tab_holding(starter));
        let group = starting_tab.and_then(|tab| tab.group);
        let position = starting_tab
            .and_then(|tab| self.position_of_tab(tab.id))
            .map_or(self.layout.tabs.len(), |position| position + 1);
        let in_each_tab = most_in_one_tab(&added, placement.room);
        let tabs = added
            .chunks(in_each_tab)
            .filter_map(|panes| tab_showing(panes, group));
        let mut next = self.clone();
        next.layout.tabs.splice(position..position, tabs);
        OpenedAgents {
            step: WorkspaceStep {
                panes_to_start: added.iter().map(launch_now).collect(),
                ..next.into()
            },
            panes: added.iter().map(|pane| pane.id).collect(),
        }
    }
}

fn shell_on_this_computer(shell: &ShellId) -> ShellId {
    match shell {
        ShellId::Wsl(_) => ShellId::system_default(Platform::Windows),
        on_this_computer => on_this_computer.clone(),
    }
}

fn launch_now(pane: &LayoutPane) -> PaneLaunch {
    PaneLaunch {
        is_agent_wanted_now: true,
        ..PaneLaunch::from(pane)
    }
}

fn leaves_of(panes: &[LayoutPane]) -> Vec<SplitTree> {
    panes.iter().cloned().map(SplitTree::Pane).collect()
}

const fn across(direction: SplitDirection) -> SplitDirection {
    match direction {
        SplitDirection::SideBySide => SplitDirection::Stacked,
        SplitDirection::Stacked => SplitDirection::SideBySide,
    }
}

fn grid_of(panes: &[LayoutPane]) -> Option<SplitTree> {
    let rows = panes
        .chunks(columns_for(panes.len()).max(1))
        .filter_map(|row| SplitTree::in_equal_parts(SplitDirection::SideBySide, leaves_of(row)))
        .collect();
    SplitTree::in_equal_parts(SplitDirection::Stacked, rows)
}

fn columns_for(count: usize) -> usize {
    if count <= MOST_AGENTS_SIDE_BY_SIDE {
        return count;
    }
    (1..count)
        .find(|columns| columns * columns >= count)
        .unwrap_or(count)
}

fn most_in_one_tab(panes: &[LayoutPane], room: TabRoom) -> usize {
    (1..=panes.len())
        .rev()
        .find(|count| fits_in_one_tab(&panes[..*count], room))
        .unwrap_or(1)
}

fn fits_in_one_tab(panes: &[LayoutPane], room: TabRoom) -> bool {
    grid_of(panes).is_some_and(|grid| {
        grid.pane_areas()
            .into_iter()
            .all(|pane| room.can_hold(pane.area))
    })
}

fn tab_showing(panes: &[LayoutPane], group: Option<GroupId>) -> Option<Tab> {
    let first = panes.first()?;
    Some(Tab {
        id: TabId::unique(),
        splits: grid_of(panes)?,
        ..Tab::with_one_pane(group, first.clone())
    })
}
