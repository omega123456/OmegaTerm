use crate::contract::colours::{Colour, ColourChanges};
use crate::contract::identifiers::{GroupId, TabId};
use crate::contract::layout::{GROUP_COLOURS, Group, Tab};

use super::state::{Workspace, WorkspaceStep};
use super::tab_names::copied_name;
use super::tabs::Step;

const NEW_GROUP_NAME: &str = "New group";

impl Workspace {
    pub fn with_new_group(&self) -> Self {
        let mut next = self.clone();
        next.layout.groups.push(Group {
            id: GroupId::unique(),
            name: NEW_GROUP_NAME.into(),
            colour: self.free_group_colour(),
            is_folded: false,
            colors: ColourChanges::new(),
        });
        next
    }

    pub fn with_tab_in_new_group(&self, tab: TabId) -> Self {
        if self.tab(tab).is_none() {
            return self.clone();
        }
        let next = self.with_new_group();
        let new_group = next.layout.groups.last().map(|group| group.id);
        next.with_tab_in_group(tab, new_group)
    }

    pub fn with_renamed_group(&self, group: GroupId, name: &str) -> Self {
        let name = name.trim();
        if name.is_empty() {
            return self.clone();
        }
        self.with_group_change(group, |group| group.name = name.into())
    }

    pub fn with_group_colour(&self, group: GroupId, colour: Colour) -> Self {
        self.with_group_change(group, |group| group.colour = colour)
    }

    pub fn with_group_folded(&self, group: GroupId, is_folded: bool) -> Self {
        self.with_group_change(group, |group| group.is_folded = is_folded)
    }

    pub fn with_group_before(&self, moved: GroupId, target: GroupId) -> Self {
        let (Some(moved_group), Some(_)) = (self.group(moved), self.group(target)) else {
            return self.clone();
        };
        if moved == target {
            return self.clone();
        }
        let mut next = self.clone();
        next.layout.groups.retain(|group| group.id != moved);
        let position = next.position_of_group(target).unwrap_or_default();
        next.layout.groups.insert(position, moved_group.clone());
        next
    }

    pub fn with_nudged_group(&self, group: GroupId, step: Step) -> Self {
        let mut next = self.clone();
        if let Some(position) = self.position_of_group(group) {
            step.swap(&mut next.layout.groups, position);
        }
        next
    }

    pub fn without_group(&self, removed: GroupId) -> Self {
        let mut next = self.clone();
        next.layout.groups.retain(|group| group.id != removed);
        for tab in &mut next.layout.tabs {
            tab.group = tab.group.filter(|group| *group != removed);
        }
        next
    }

    pub fn duplicate_group(&self, group: GroupId) -> WorkspaceStep {
        let Some(position) = self.position_of_group(group) else {
            return self.clone().into();
        };
        let original = &self.layout.groups[position];
        let copy = Group {
            id: GroupId::unique(),
            name: copied_name(&original.name),
            ..original.clone()
        };
        let copied_tabs: Vec<Tab> = self
            .tabs_in_group(Some(group))
            .into_iter()
            .map(|tab| Tab {
                id: TabId::unique(),
                group: Some(copy.id),
                ..tab.with_new_panes(&|pane| self.new_panes.fresh_copy_of(pane))
            })
            .collect();
        let panes_to_start = copied_tabs.iter().flat_map(Tab::launches).collect();
        let mut next = self.clone();
        next.layout.groups.insert(position + 1, copy);
        next.layout.tabs.extend(copied_tabs);
        WorkspaceStep {
            panes_to_start,
            ..next.into()
        }
    }

    fn position_of_group(&self, group: GroupId) -> Option<usize> {
        self.layout
            .groups
            .iter()
            .position(|candidate| candidate.id == group)
    }

    fn free_group_colour(&self) -> Colour {
        let is_used = |colour: &Colour| {
            self.layout
                .groups
                .iter()
                .any(|group| group.colour == *colour)
        };
        GROUP_COLOURS
            .into_iter()
            .find(|colour| !is_used(colour))
            .unwrap_or(GROUP_COLOURS[0])
    }
}
