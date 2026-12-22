use crate::contract::agents::AgentStatus;
use crate::contract::identifiers::{GroupId, PaneId, TabId};

use super::state::Workspace;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UrgentPane {
    pub pane: PaneId,
    pub status: AgentStatus,
}

impl Workspace {
    pub fn most_urgent_in_tab(
        &self,
        tab: TabId,
        status_of: impl Fn(PaneId) -> Option<AgentStatus>,
    ) -> Option<UrgentPane> {
        most_urgent(self.tab(tab)?.splits.pane_ids(), status_of)
    }

    pub fn most_urgent_in_group(
        &self,
        group: GroupId,
        status_of: impl Fn(PaneId) -> Option<AgentStatus>,
    ) -> Option<UrgentPane> {
        let panes = self
            .tabs_in_group(Some(group))
            .into_iter()
            .flat_map(|tab| tab.splits.pane_ids());
        most_urgent(panes, status_of)
    }
}

fn most_urgent(
    panes: impl IntoIterator<Item = PaneId>,
    status_of: impl Fn(PaneId) -> Option<AgentStatus>,
) -> Option<UrgentPane> {
    panes
        .into_iter()
        .filter_map(|pane| status_of(pane).map(|status| UrgentPane { pane, status }))
        .min_by_key(|urgent| urgent.status)
}
