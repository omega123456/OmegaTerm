use std::path::PathBuf;

use crate::contract::identifiers::{PaneId, TabId};
use crate::contract::layout::{LayoutPane, SplitTree, Tab};
use crate::contract::shells::PaneLaunch;

use super::pane_agents::ResumeOrder;
use super::split_tree::{Edge, MOST_NESTED_SPLITS, Neighbour};
use super::state::{Workspace, WorkspaceStep};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClosedPart {
    WholeTab,
    Pane(PaneId),
}

#[derive(Clone, Debug, PartialEq)]
pub struct JustClosed {
    part: ClosedPart,
    tab: Tab,
    position: usize,
}

impl ClosedPart {
    pub const fn message(self) -> &'static str {
        match self {
            Self::WholeTab => "Tab closed",
            Self::Pane(_) => "Pane closed",
        }
    }
}

impl Workspace {
    pub fn just_closed(&self) -> Option<ClosedPart> {
        self.just_closed.as_ref().map(|closed| closed.part)
    }

    pub fn close_pane(&self, pane: PaneId) -> WorkspaceStep {
        let Some(tab) = self.tab_holding(pane) else {
            return self.clone().into();
        };
        if !tab.splits.has_several_panes() {
            return self.close_tab(tab.id);
        }
        let mut next = self.without_pane(pane);
        next.just_closed = self.remembered(tab.id, ClosedPart::Pane(pane));
        WorkspaceStep {
            panes_to_stop: vec![pane],
            ..next.into()
        }
    }

    pub fn close_tab(&self, tab: TabId) -> WorkspaceStep {
        let Some(closed) = self.tab(tab) else {
            return self.clone().into();
        };
        let mut next = self.without_tab(tab);
        next.just_closed = self.remembered(tab, ClosedPart::WholeTab);
        WorkspaceStep {
            panes_to_stop: closed.splits.pane_ids(),
            ..next.keep_one_tab_open()
        }
    }

    pub fn close_for_good(&self, panes: &[PaneId]) -> WorkspaceStep {
        let without_panes = panes.iter().fold(self.clone(), |workspace, pane| {
            workspace.without_pane(*pane)
        });
        WorkspaceStep {
            panes_to_stop: panes.to_vec(),
            ..without_panes.keep_one_tab_open()
        }
    }

    pub fn reopen_closed(&self) -> WorkspaceStep {
        let mut next = self.clone();
        let Some(closed) = next.just_closed.take() else {
            return next.into();
        };
        match closed.part {
            ClosedPart::WholeTab => next.reopen_tab(&closed),
            ClosedPart::Pane(pane) => next
                .reopen_pane(pane, &closed)
                .unwrap_or_else(|| next.reopen_pane_as_tab(pane, &closed)),
        }
    }

    pub fn missing_folders_of_closed(&self) -> Vec<PathBuf> {
        let Some(closed) = &self.just_closed else {
            return Vec::new();
        };
        match closed.part {
            ClosedPart::WholeTab => closed.tab.missing_folders(),
            ClosedPart::Pane(pane) => closed.tab.missing_folder_of(pane).into_iter().collect(),
        }
    }

    fn remembered(&self, tab: TabId, part: ClosedPart) -> Option<JustClosed> {
        Some(JustClosed {
            part,
            tab: self.tab(tab)?.clone(),
            position: self.position_of_tab(tab)?,
        })
    }

    fn order_with<'panes>(&'panes self, closed: &'panes JustClosed) -> ResumeOrder<'panes> {
        ResumeOrder::of(self.layout.tabs.iter().chain([&closed.tab]))
    }

    fn reopen_tab(&self, closed: &JustClosed) -> WorkspaceStep {
        let order = self.order_with(closed);
        let tab = closed
            .tab
            .with_new_panes(&|pane| order.resumed_copy_of(pane, &self.new_panes));
        self.insert_tab(closed.position, tab)
    }

    fn reopen_pane(&self, closed_pane: PaneId, closed: &JustClosed) -> Option<WorkspaceStep> {
        let tab = self.tab(closed.tab.id)?;
        let fresh = self
            .order_with(closed)
            .resumed_copy_of(closed.tab.splits.pane(closed_pane)?, &self.new_panes);
        let splits = closed
            .splits_with_reopened(&fresh, tab)
            .or_else(|| splits_beside_focused(&fresh, tab))?;
        let next = self
            .with_tab_change(tab.id, |tab| {
                tab.splits = splits;
                tab.zoomed_pane = None;
            })
            .with_focused_pane(fresh.id);
        Some(WorkspaceStep {
            panes_to_start: vec![PaneLaunch::from(&fresh)],
            ..next.into()
        })
    }

    fn reopen_pane_as_tab(&self, closed_pane: PaneId, closed: &JustClosed) -> WorkspaceStep {
        let Some(pane) = closed.tab.splits.pane(closed_pane) else {
            return self.clone().into();
        };
        let fresh = self
            .order_with(closed)
            .resumed_copy_of(pane, &self.new_panes);
        let own_tab = Tab {
            id: TabId::unique(),
            focused_pane: fresh.id,
            zoomed_pane: None,
            splits: SplitTree::Pane(fresh),
            ..closed.tab.clone()
        };
        self.insert_tab(closed.position, own_tab)
    }
}

impl JustClosed {
    fn splits_with_reopened(&self, fresh: &LayoutPane, tab: &Tab) -> Option<SplitTree> {
        let ClosedPart::Pane(closed_pane) = self.part else {
            return None;
        };
        let left_after_closing = self.tab.splits.without_pane(closed_pane)?;
        let is_layout_unchanged = left_after_closing.has_same_layout_as(&tab.splits);
        is_layout_unchanged.then(|| {
            self.tab
                .splits
                .with_each_pane(&|pane| tab.splits.pane(pane.id).unwrap_or(fresh).clone())
        })
    }
}

fn splits_beside_focused(fresh: &LayoutPane, tab: &Tab) -> Option<SplitTree> {
    let neighbour = Neighbour {
        pane: tab.focused_pane,
        edge: Edge::Right,
    };
    let splits = tab.splits.with_pane_beside(neighbour, fresh);
    (splits.nested_splits() <= MOST_NESTED_SPLITS).then_some(splits)
}
