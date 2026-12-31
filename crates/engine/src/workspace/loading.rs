use std::collections::BTreeMap;

use crate::contract::identifiers::{GroupId, TabId};
use crate::contract::layout::{Group, Layout, Tab};
use crate::contract::stored_layouts::StoredLayoutId;

use super::pane_agents::ResumeOrder;
use super::state::{NewPaneDefaults, Workspace, WorkspaceStep};

pub(super) struct FreshCopy {
    pub groups: Vec<Group>,
    pub tabs: Vec<Tab>,
    pub active_tab: Option<TabId>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AddedParts {
    pub tabs: Vec<TabId>,
    groups: Vec<GroupId>,
}

impl FreshCopy {
    pub(super) fn of(saved: &Layout, new_panes: &NewPaneDefaults) -> Self {
        let new_groups: BTreeMap<GroupId, GroupId> = saved
            .groups
            .iter()
            .map(|group| (group.id, GroupId::unique()))
            .collect();
        let new_group = |group: GroupId| new_groups.get(&group).copied();
        let groups = saved.groups.iter().map(|group| Group {
            id: new_group(group.id).unwrap_or_else(GroupId::unique),
            ..group.clone()
        });
        let order = ResumeOrder::of(&saved.tabs);
        let tabs: Vec<Tab> = saved
            .tabs
            .iter()
            .map(|tab| Tab {
                id: TabId::unique(),
                name_origin: Some(tab.name_origin()),
                lists_panes: tab.lists_panes || !tab.splits.has_several_panes(),
                group: tab.group.and_then(new_group),
                ..tab.with_new_panes(&|pane| order.resumed_copy_of(pane, new_panes))
            })
            .collect();
        let active_position = saved
            .tabs
            .iter()
            .position(|tab| Some(tab.id) == saved.active_tab);
        Self {
            groups: groups.collect(),
            active_tab: active_position.map(|position| tabs[position].id),
            tabs,
        }
    }
}

impl Workspace {
    pub fn with_layout_loaded(&self, saved: &Layout) -> WorkspaceStep {
        let layout = Layout {
            window: self.layout.window,
            tab_bar: self.layout.tab_bar,
            ..saved.without_agents()
        };
        WorkspaceStep {
            panes_to_stop: self.all_panes(),
            ..Self::restore(&layout, self.new_panes.clone())
        }
    }

    pub fn with_tabs_added(&self, saved: &Layout) -> WorkspaceStep {
        let copy = FreshCopy::of(&saved.without_agents(), &self.new_panes);
        let Some(first_added) = copy.tabs.first().map(|tab| tab.id) else {
            return self.clone().into();
        };
        let panes_to_start = copy.tabs.iter().flat_map(Tab::launches).collect();
        let mut next = self.clone();
        next.layout.groups.extend(copy.groups);
        next.layout.tabs.extend(copy.tabs);
        WorkspaceStep {
            panes_to_start,
            ..next.with_shown_tab(first_added).into()
        }
    }

    pub fn parts_added_since(&self, earlier: &Self) -> AddedParts {
        let tabs = self.layout.tabs.iter().map(|tab| tab.id);
        let groups = self.layout.groups.iter().map(|group| group.id);
        AddedParts {
            tabs: tabs.filter(|tab| earlier.tab(*tab).is_none()).collect(),
            groups: groups
                .filter(|group| earlier.group(*group).is_none())
                .collect(),
        }
    }

    pub fn without_added(&self, added: &AddedParts) -> WorkspaceStep {
        let removed_tabs = added.tabs.iter().filter_map(|tab| self.tab(*tab));
        let panes_to_stop = removed_tabs.flat_map(|tab| tab.splits.pane_ids()).collect();
        let without_tabs = added
            .tabs
            .iter()
            .fold(self.clone(), |workspace, tab| workspace.without_tab(*tab));
        let next = added
            .groups
            .iter()
            .filter(|group| without_tabs.tabs_in_group(Some(**group)).is_empty())
            .fold(without_tabs.clone(), |workspace, group| {
                workspace.without_group(*group)
            });
        WorkspaceStep {
            panes_to_stop,
            ..next.keep_one_tab_open()
        }
    }

    pub fn with_loaded_from(&self, layout: Option<&StoredLayoutId>) -> Self {
        let mut next = self.clone();
        next.layout.loaded_from = layout.cloned();
        next
    }
}
