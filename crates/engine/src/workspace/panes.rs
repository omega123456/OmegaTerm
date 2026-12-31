use std::path::{Path, PathBuf};

use crate::contract::identifiers::{PaneId, TabId};
use crate::contract::layout::{LayoutPane, SplitTree, Tab};
use crate::contract::shells::PaneLaunch;

use super::split_tree::{Edge, MOST_NESTED_SPLITS, Neighbour, Side};
use super::state::{Workspace, WorkspaceStep};
use super::tab_room::TabRoom;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanePlacement {
    pub neighbour: Neighbour,
    pub room: TabRoom,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct Divider {
    pub tab: TabId,
    pub path: Vec<Side>,
}

pub(super) struct RearrangedTab {
    pub tab: TabId,
    pub splits: SplitTree,
    pub room: TabRoom,
}

impl Workspace {
    pub fn split_pane(&self, placement: PanePlacement) -> Option<WorkspaceStep> {
        let original = self.pane(placement.neighbour.pane)?;
        let added = self.new_panes.fresh_copy_of(original);
        self.add_pane(&added, placement)
    }

    pub fn split_pane_in(&self, placement: PanePlacement, folder: &Path) -> Option<WorkspaceStep> {
        let original = self.pane(placement.neighbour.pane)?;
        let added = self.new_panes.fresh_pane(&original.shell, folder);
        self.add_pane(&added, placement)
    }

    fn add_pane(&self, added: &LayoutPane, placement: PanePlacement) -> Option<WorkspaceStep> {
        let rearranged = self.with_pane_placed(added, placement)?;
        Some(WorkspaceStep {
            panes_to_start: vec![PaneLaunch::from(added)],
            ..rearranged.into()
        })
    }

    pub fn with_pane_moved(&self, moved: PaneId, placement: PanePlacement) -> Option<Self> {
        if moved == placement.neighbour.pane {
            return None;
        }
        let moved_pane = self.pane(moved)?;
        let without_moved = self.without_pane(moved);
        let rearranged = without_moved.rearranged_tab(moved_pane, placement)?;
        let is_allowed = self.accepts(&rearranged, [moved, placement.neighbour.pane]);
        is_allowed.then(|| without_moved.with_rearranged_tab(rearranged, moved))
    }

    fn with_pane_placed(&self, added: &LayoutPane, placement: PanePlacement) -> Option<Self> {
        let rearranged = self.rearranged_tab(added, placement)?;
        let is_allowed = self.accepts(&rearranged, [added.id, placement.neighbour.pane]);
        if !is_allowed {
            return None;
        }
        let original = self.tab(rearranged.tab)?;
        let split = self.with_rearranged_tab(rearranged, added.id);
        let needs_expansion = !original.lists_panes && !original.splits.has_several_panes();
        if needs_expansion {
            return Some(split.with_panes_listed(original.id, true));
        }
        Some(split)
    }

    fn rearranged_tab(
        &self,
        added: &LayoutPane,
        placement: PanePlacement,
    ) -> Option<RearrangedTab> {
        let tab = self.tab_holding(placement.neighbour.pane)?;
        Some(RearrangedTab {
            tab: tab.id,
            splits: tab.splits.with_pane_beside(placement.neighbour, added),
            room: placement.room,
        })
    }

    pub(super) fn accepts(
        &self,
        rearranged: &RearrangedTab,
        touched_panes: impl IntoIterator<Item = PaneId>,
    ) -> bool {
        let is_nested_too_deeply = rearranged.splits.nested_splits() > MOST_NESTED_SPLITS;
        let is_any_squeezed = touched_panes
            .into_iter()
            .any(|pane| self.is_squeezed(pane, rearranged));
        !is_nested_too_deeply && !is_any_squeezed
    }

    fn is_squeezed(&self, pane: PaneId, rearranged: &RearrangedTab) -> bool {
        let area_before = self
            .tab_holding(pane)
            .and_then(|tab| tab.splits.area_of(pane));
        rearranged.splits.area_of(pane).is_some_and(|area| {
            let shrinks = area_before.is_none_or(|before| area.is_smaller_than(before));
            shrinks && !rearranged.room.can_hold(area)
        })
    }

    fn with_rearranged_tab(&self, rearranged: RearrangedTab, focused: PaneId) -> Self {
        self.with_tab_change(rearranged.tab, |tab| {
            tab.splits = rearranged.splits;
            tab.zoomed_pane = None;
        })
        .with_focused_pane(focused)
    }

    pub fn with_pane_in_own_tab(&self, pane: PaneId) -> Self {
        let Some(tab) = self.tab_holding(pane) else {
            return self.clone();
        };
        let Some(moved_pane) = tab.splits.pane(pane) else {
            return self.clone();
        };
        if !tab.splits.has_several_panes() {
            return self.clone();
        }
        let own_tab = Tab::with_one_pane(tab.group, moved_pane.clone());
        self.without_pane(pane).add_tab(own_tab).workspace
    }

    pub fn with_focused_pane(&self, pane: PaneId) -> Self {
        let Some(tab) = self.tab_holding(pane).map(|tab| tab.id) else {
            return self.clone();
        };
        self.with_tab_change(tab, |tab| {
            tab.focused_pane = pane;
            tab.zoomed_pane = tab.zoomed_pane.filter(|zoomed| *zoomed == pane);
        })
        .with_shown_tab(tab)
    }

    pub fn with_focus_moved(&self, towards: Edge) -> Self {
        self.active_tab()
            .and_then(|tab| tab.splits.neighbour_of(tab.focused_pane, towards))
            .map_or_else(
                || self.clone(),
                |neighbour| self.with_focused_pane(neighbour),
            )
    }

    pub fn with_zoom_switched(&self, pane: PaneId) -> Self {
        let Some(tab) = self.tab_holding(pane) else {
            return self.clone();
        };
        let becomes_zoomed = tab.splits.has_several_panes() && tab.zoomed_pane != Some(pane);
        self.with_tab_change(tab.id, |tab| {
            tab.zoomed_pane = becomes_zoomed.then_some(pane);
            tab.focused_pane = pane;
        })
    }

    pub fn with_equal_panes(&self, tab: TabId) -> Self {
        self.with_tab_change(tab, |tab| tab.splits = tab.splits.with_equal_panes())
    }

    pub fn with_divider_moved(&self, pane: PaneId, towards: Edge) -> Self {
        let Some(tab) = self.tab_holding(pane) else {
            return self.clone();
        };
        let Some(splits) = tab.splits.with_moved_divider(pane, towards) else {
            return self.clone();
        };
        self.with_tab_change(tab.id, |tab| tab.splits = splits)
    }

    pub fn with_divider_at(&self, divider: &Divider, first_share: f64) -> Self {
        self.with_tab_change(divider.tab, |tab| {
            tab.splits = tab.splits.with_share_at(&divider.path, first_share);
        })
    }

    pub fn with_pane_folder(&self, pane: PaneId, folder: PathBuf) -> Self {
        self.with_pane_change(pane, |pane| pane.folder = folder)
    }

    pub(super) fn with_pane_change(
        &self,
        pane: PaneId,
        change: impl FnOnce(&mut LayoutPane),
    ) -> Self {
        let (Some(tab), Some(original)) = (self.tab_holding(pane), self.pane(pane)) else {
            return self.clone();
        };
        let mut changed = original.clone();
        change(&mut changed);
        let splits = tab.splits.with_changed_pane(&changed);
        self.with_tab_change(tab.id, |tab| tab.splits = splits)
    }

    pub(super) fn without_pane(&self, removed: PaneId) -> Self {
        let Some(tab) = self.tab_holding(removed) else {
            return self.clone();
        };
        let Some(remaining) = tab.splits.without_pane(removed) else {
            return self.without_tab(tab.id);
        };
        let new_focus = focus_after_removing(removed, tab);
        self.with_tab_change(tab.id, |tab| {
            tab.focused_pane = new_focus;
            tab.zoomed_pane = None;
            tab.splits = remaining;
        })
    }

    pub(super) fn without_tab(&self, removed: TabId) -> Self {
        let mut next = self.clone();
        next.layout.tabs.retain(|tab| tab.id != removed);
        next
    }
}

fn focus_after_removing(removed: PaneId, tab: &Tab) -> PaneId {
    if tab.focused_pane != removed {
        return tab.focused_pane;
    }
    let panes = tab.splits.pane_ids();
    let position = panes.iter().position(|pane| *pane == removed);
    let before = position.and_then(|position| position.checked_sub(1));
    let remaining: Vec<PaneId> = panes.into_iter().filter(|pane| *pane != removed).collect();
    remaining
        .get(before.unwrap_or_default())
        .copied()
        .unwrap_or(removed)
}
