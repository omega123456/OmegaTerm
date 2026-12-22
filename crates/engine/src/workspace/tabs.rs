use crate::contract::colours::ColourChanges;
use crate::contract::identifiers::{GroupId, TabId};
use crate::contract::layout::{LayoutPane, SplitTree, Tab, TabIcon};
use crate::contract::shells::{PaneLaunch, ShellId};

use super::state::{Workspace, WorkspaceStep, launches_of};

const AGENT_COMMAND: &str = "claude";
const AGENT_TAB_NAME: &str = "New agent";
const FIRST_TAB_NAME: &str = "Terminal";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Step {
    Back,
    Forward,
}

impl Step {
    const fn from(self, position: usize) -> Option<usize> {
        match self {
            Self::Back => position.checked_sub(1),
            Self::Forward => position.checked_add(1),
        }
    }

    pub(super) fn swap<Item>(self, items: &mut [Item], position: usize) {
        let neighbour = self
            .from(position)
            .filter(|neighbour| *neighbour < items.len());
        if let Some(neighbour) = neighbour {
            items.swap(position, neighbour);
        }
    }
}

impl Workspace {
    pub fn open_tab(&self, shell: &ShellId, group: Option<GroupId>) -> WorkspaceStep {
        let pane = self.new_panes.fresh_pane(shell, &self.new_panes.home);
        self.add_tab(Tab::with_one_pane(&shell.label(), group, pane))
    }

    pub fn open_agent_tab(&self) -> WorkspaceStep {
        let folder = self
            .focused_pane()
            .map_or(&self.new_panes.home, |pane| &pane.folder);
        let pane = self.new_panes.fresh_pane(self.default_shell(), folder);
        let mut step = self.add_tab(Tab::with_one_pane(
            AGENT_TAB_NAME,
            self.active_group(),
            pane,
        ));
        for launch in &mut step.panes_to_start {
            launch.first_command = Some(AGENT_COMMAND.into());
        }
        step
    }

    pub fn duplicate_tab(&self, tab: TabId) -> WorkspaceStep {
        let Some(position) = self.position_of_tab(tab) else {
            return self.clone().into();
        };
        let original = &self.layout.tabs[position];
        let copy = Tab {
            id: TabId::unique(),
            name: format!("{} copy", original.name),
            ..original.with_fresh_panes(&self.new_panes)
        };
        self.insert_tab(position + 1, copy)
    }

    pub fn with_shown_tab(&self, tab: TabId) -> Self {
        let Some(shown) = self.tab(tab) else {
            return self.clone();
        };
        let mut next = match shown.group {
            Some(group) => self.with_group_folded(group, false),
            None => self.clone(),
        };
        next.layout.active_tab = Some(tab);
        next
    }

    pub fn with_neighbour_tab_shown(&self, step: Step) -> Self {
        let tabs = self.tabs_in_shown_order();
        let active_position = tabs
            .iter()
            .position(|tab| Some(tab.id) == self.layout.active_tab);
        let neighbour = active_position
            .and_then(|position| step.from(position))
            .and_then(|position| tabs.get(position));
        let first_after_wrapping = match step {
            Step::Back => tabs.last(),
            Step::Forward => tabs.first(),
        };
        neighbour
            .or(first_after_wrapping)
            .map_or_else(|| self.clone(), |tab| self.with_shown_tab(tab.id))
    }

    pub fn with_renamed_tab(&self, tab: TabId, name: &str) -> Self {
        self.with_tab_change(tab, |tab| replace_name(&mut tab.name, name))
    }

    pub fn with_tab_icon(&self, tab: TabId, icon: Option<TabIcon>) -> Self {
        self.with_tab_change(tab, |tab| tab.icon = icon)
    }

    pub fn with_panes_listed(&self, tab: TabId, lists_panes: bool) -> Self {
        self.with_tab_change(tab, |tab| tab.lists_panes = lists_panes)
    }

    pub fn with_tab_in_group(&self, tab: TabId, group: Option<GroupId>) -> Self {
        let Some(group) = group else {
            return self.with_tab_change(tab, |tab| tab.group = None);
        };
        if self.group(group).is_none() {
            return self.clone();
        }
        self.with_tab_change(tab, |tab| tab.group = Some(group))
            .with_group_folded(group, false)
    }

    pub fn with_tab_before(&self, moved: TabId, target: TabId) -> Self {
        let (Some(moved_tab), Some(target_tab)) = (self.tab(moved), self.tab(target)) else {
            return self.clone();
        };
        if moved == target {
            return self.clone();
        }
        let moved_tab = Tab {
            group: target_tab.group,
            ..moved_tab.clone()
        };
        let mut next = self.clone();
        next.layout.tabs.retain(|tab| tab.id != moved);
        let position = next.position_of_tab(target).unwrap_or_default();
        next.layout.tabs.insert(position, moved_tab);
        next
    }

    pub fn with_nudged_tab(&self, tab: TabId, step: Step) -> Self {
        let Some(group) = self.tab(tab).map(|tab| tab.group) else {
            return self.clone();
        };
        let mut siblings: Vec<Tab> = self.tabs_in_group(group).into_iter().cloned().collect();
        let position = siblings.iter().position(|sibling| sibling.id == tab);
        step.swap(&mut siblings, position.unwrap_or_default());
        let mut next = self.clone();
        let places = next.layout.tabs.iter_mut().filter(|tab| tab.group == group);
        for (place, sibling) in places.zip(siblings) {
            *place = sibling;
        }
        next
    }

    pub(super) fn position_of_tab(&self, tab: TabId) -> Option<usize> {
        self.layout
            .tabs
            .iter()
            .position(|candidate| candidate.id == tab)
    }

    pub(super) fn add_tab(&self, tab: Tab) -> WorkspaceStep {
        self.insert_tab(self.layout.tabs.len(), tab)
    }

    pub(super) fn insert_tab(&self, position: usize, tab: Tab) -> WorkspaceStep {
        let mut next = self.clone();
        let panes_to_start = launches_of(&tab.splits);
        let group_exists = tab.group.is_some_and(|group| self.group(group).is_some());
        let tab = Tab {
            group: tab.group.filter(|_| group_exists),
            ..tab
        };
        let id = tab.id;
        next.layout
            .tabs
            .insert(position.min(self.layout.tabs.len()), tab);
        WorkspaceStep {
            panes_to_start,
            ..next.with_shown_tab(id).into()
        }
    }

    pub(super) fn keep_one_tab_open(&self) -> WorkspaceStep {
        let Some(first_tab) = self.layout.tabs.first() else {
            return self.open_first_tab();
        };
        if self.active_tab().is_none() {
            return self.with_shown_tab(first_tab.id).into();
        }
        self.clone().into()
    }

    fn open_first_tab(&self) -> WorkspaceStep {
        let home = &self.new_panes.home;
        let pane = self.new_panes.fresh_pane(self.default_shell(), home);
        self.add_tab(Tab::with_one_pane(FIRST_TAB_NAME, None, pane))
    }
}

pub(super) fn replace_name(name: &mut String, new_name: &str) {
    let new_name = new_name.trim();
    if !new_name.is_empty() {
        *name = new_name.into();
    }
}

impl Tab {
    pub(super) fn with_one_pane(name: &str, group: Option<GroupId>, pane: LayoutPane) -> Self {
        Self {
            id: TabId::unique(),
            name: name.into(),
            icon: None,
            group,
            lists_panes: false,
            focused_pane: pane.id,
            zoomed_pane: None,
            colors: ColourChanges::new(),
            splits: SplitTree::Pane(pane),
        }
    }

    pub fn launches(&self) -> Vec<PaneLaunch> {
        launches_of(&self.splits)
    }
}
