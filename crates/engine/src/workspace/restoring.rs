use std::collections::BTreeMap;

use crate::contract::identifiers::{GroupId, TabId};
use crate::contract::layout::{Group, Layout, Tab};

use super::pane_agents::ResumeOrder;
use super::state::{NewPaneDefaults, Workspace, WorkspaceStep};

impl Workspace {
    pub fn restore(saved: &Layout, new_panes: NewPaneDefaults) -> WorkspaceStep {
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
                group: tab.group.and_then(new_group),
                ..tab.with_new_panes(&|pane| order.resumed_copy_of(pane, &new_panes))
            })
            .collect();
        let active_position = saved
            .tabs
            .iter()
            .position(|tab| Some(tab.id) == saved.active_tab);
        let layout = Layout {
            window: saved.window,
            tab_bar: saved.tab_bar.with_width(saved.tab_bar.width),
            active_tab: active_position.map(|position| tabs[position].id),
            groups: groups.collect(),
            tabs,
        };
        let restored = Self {
            layout,
            new_panes,
            just_closed: None,
        };
        let workspace = restored.keep_one_tab_open().workspace;
        let panes_to_start = workspace
            .layout
            .tabs
            .iter()
            .flat_map(Tab::launches)
            .collect();
        WorkspaceStep {
            panes_to_start,
            ..workspace.into()
        }
    }
}
