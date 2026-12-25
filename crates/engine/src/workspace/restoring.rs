use crate::contract::layout::{Layout, Tab};

use super::loading::FreshCopy;
use super::state::{NewPaneDefaults, Workspace, WorkspaceStep};

impl Workspace {
    pub fn restore(saved: &Layout, new_panes: NewPaneDefaults) -> WorkspaceStep {
        let copy = FreshCopy::of(saved, &new_panes);
        let layout = Layout {
            window: saved.window,
            tab_bar: saved.tab_bar.with_width(saved.tab_bar.width),
            active_tab: copy.active_tab,
            groups: copy.groups,
            tabs: copy.tabs,
            loaded_from: saved.loaded_from.clone(),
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
