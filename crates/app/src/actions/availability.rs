use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::workspace::split_tree::{Edge, Neighbour};

use crate::application::changing::NO_ROOM_NOTE;
use crate::application::state::Application;

const NEEDS_A_REPOSITORY: &str = "Needs a local git repository";
const NEEDS_A_PANE_IN_A_REPOSITORY: &str = "Needs an open pane in a local git repository";
const NEEDS_A_WORKTREE: &str = "Needs a pane in a worktree";
const NEEDS_SEVERAL_PANES: &str = "Needs a tab with several panes";
const NEEDS_A_TAB: &str = "Needs an open tab";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Availability {
    Available,
    Disabled(&'static str),
    Hidden(&'static str),
}

impl Availability {
    const fn disabled_unless(is_available: bool, reason: &'static str) -> Self {
        if is_available {
            return Self::Available;
        }
        Self::Disabled(reason)
    }

    const fn hidden_unless(is_available: bool, reason: &'static str) -> Self {
        if is_available {
            return Self::Available;
        }
        Self::Hidden(reason)
    }

    pub const fn is_available(self) -> bool {
        matches!(self, Self::Available)
    }

    pub const fn is_hidden(self) -> bool {
        matches!(self, Self::Hidden(_))
    }

    pub const fn reason(self) -> Option<&'static str> {
        match self {
            Self::Available => None,
            Self::Disabled(reason) | Self::Hidden(reason) => Some(reason),
        }
    }
}

impl Application {
    pub fn availability_of(&self, action: ShortcutAction, pane: Option<PaneId>) -> Availability {
        match action {
            ShortcutAction::NewWorktree => {
                Availability::disabled_unless(self.is_in_repository(pane), NEEDS_A_REPOSITORY)
            }
            ShortcutAction::SplitRightInWorktree => self.worktree_split(pane, Edge::Right),
            ShortcutAction::SplitDownInWorktree => self.worktree_split(pane, Edge::Bottom),
            ShortcutAction::CleanUpWorktrees => Availability::disabled_unless(
                self.has_worktree_projects(),
                NEEDS_A_PANE_IN_A_REPOSITORY,
            ),
            ShortcutAction::ClosePaneAndRemoveWorktree => {
                let is_in_worktree = pane.is_some_and(|pane| self.is_in_worktree(pane));
                Availability::hidden_unless(is_in_worktree, NEEDS_A_WORKTREE)
            }
            ShortcutAction::MovePaneToOwnTab => {
                Availability::disabled_unless(self.shares_its_tab(pane), NEEDS_SEVERAL_PANES)
            }
            ShortcutAction::MoveTabToNewGroup => {
                let tab = pane.and_then(|pane| self.workspace().tab_holding(pane));
                Availability::disabled_unless(tab.is_some(), NEEDS_A_TAB)
            }
            _ => Availability::Available,
        }
    }

    fn worktree_split(&self, pane: Option<PaneId>, edge: Edge) -> Availability {
        if !self.is_in_repository(pane) {
            return Availability::Disabled(NEEDS_A_REPOSITORY);
        }
        let has_room = pane.is_some_and(|pane| self.has_room_beside(Neighbour { pane, edge }));
        Availability::disabled_unless(has_room, NO_ROOM_NOTE)
    }

    fn is_in_repository(&self, pane: Option<PaneId>) -> bool {
        pane.and_then(|pane| self.repository_of(pane)).is_some()
    }

    fn shares_its_tab(&self, pane: Option<PaneId>) -> bool {
        pane.and_then(|pane| self.workspace().tab_holding(pane))
            .is_some_and(|tab| tab.splits.has_several_panes())
    }
}
