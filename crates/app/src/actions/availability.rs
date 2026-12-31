use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::layout::Tab;
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::workspace::split_tree::{Edge, Neighbour};

use crate::application::changing::{NO_ROOM_NOTE, NOBODY_WAITS_NOTE};
use crate::application::state::Application;

const NEEDS_A_REPOSITORY: &str = "Needs a local git repository";
const NEEDS_A_PANE_IN_A_REPOSITORY: &str = "Needs an open pane in a local git repository";
const NEEDS_A_SPLIT_TO_A_SERVER: &str = "Needs a pane whose usual split logs in to a server";
const NEEDS_A_WORKTREE: &str = "Needs a pane in a worktree";
const NEEDS_SEVERAL_PANES: &str = "Needs a tab with several panes";
const NEEDS_A_PANE: &str = "Needs an open pane";
const NEEDS_A_TAB: &str = "Needs an open tab";
const NEEDS_SEVERAL_TABS: &str = "Needs several tabs";
const NO_PANE_ON_THAT_SIDE: &str = "There is no pane on that side";
const NO_DIVIDER_THAT_WAY: &str = "There is no divider to move that way";
const NOTHING_WAS_CLOSED: &str = "Nothing was closed yet";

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

pub const fn explains_a_refused_shortcut(action: ShortcutAction) -> bool {
    matches!(
        action,
        ShortcutAction::NewWorktree
            | ShortcutAction::SplitRightInWorktree
            | ShortcutAction::SplitDownInWorktree
            | ShortcutAction::SplitRightHere
            | ShortcutAction::SplitDownHere
            | ShortcutAction::CleanUpWorktrees
            | ShortcutAction::ClosePaneAndRemoveWorktree
            | ShortcutAction::MovePaneToOwnTab
            | ShortcutAction::MoveTabToNewGroup
    )
}

impl Application {
    pub fn availability_of(&self, action: ShortcutAction, pane: Option<PaneId>) -> Availability {
        match action {
            ShortcutAction::SplitRight => self.split(pane, Edge::Right),
            ShortcutAction::SplitDown => self.split(pane, Edge::Bottom),
            ShortcutAction::SplitRightHere => self.split_on_this_computer(pane, Edge::Right),
            ShortcutAction::SplitDownHere => self.split_on_this_computer(pane, Edge::Bottom),
            ShortcutAction::ClosePane
            | ShortcutAction::Copy
            | ShortcutAction::Paste
            | ShortcutAction::Find
            | ShortcutAction::FindNext
            | ShortcutAction::FindPrevious
            | ShortcutAction::ScrollToBottom => {
                Availability::disabled_unless(pane.is_some(), NEEDS_A_PANE)
            }
            ShortcutAction::Zoom
            | ShortcutAction::EqualPanes
            | ShortcutAction::MovePaneToOwnTab => {
                Availability::disabled_unless(self.shares_its_tab(pane), NEEDS_SEVERAL_PANES)
            }
            ShortcutAction::FocusLeft => self.focus_move(pane, Edge::Left),
            ShortcutAction::FocusRight => self.focus_move(pane, Edge::Right),
            ShortcutAction::FocusUp => self.focus_move(pane, Edge::Top),
            ShortcutAction::FocusDown => self.focus_move(pane, Edge::Bottom),
            ShortcutAction::ResizeLeft => self.divider_move(pane, Edge::Left),
            ShortcutAction::ResizeRight => self.divider_move(pane, Edge::Right),
            ShortcutAction::ResizeUp => self.divider_move(pane, Edge::Top),
            ShortcutAction::ResizeDown => self.divider_move(pane, Edge::Bottom),
            ShortcutAction::DuplicateTab
            | ShortcutAction::CloseTab
            | ShortcutAction::RenameTab
            | ShortcutAction::MoveTabToNewGroup => {
                Availability::disabled_unless(self.tab_of(pane).is_some(), NEEDS_A_TAB)
            }
            ShortcutAction::NextTab | ShortcutAction::PreviousTab => {
                let has_several_tabs = self.workspace().layout().tabs.len() > 1;
                Availability::disabled_unless(has_several_tabs, NEEDS_SEVERAL_TABS)
            }
            ShortcutAction::ReopenClosed => {
                let was_closed = self.workspace().just_closed().is_some();
                Availability::disabled_unless(was_closed, NOTHING_WAS_CLOSED)
            }
            ShortcutAction::NextWaiting => {
                Availability::disabled_unless(self.has_next_waiting(), NOBODY_WAITS_NOTE)
            }
            _ => self.worktree_availability(action, pane),
        }
    }

    fn worktree_availability(&self, action: ShortcutAction, pane: Option<PaneId>) -> Availability {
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
            _ => Availability::Available,
        }
    }

    fn split(&self, pane: Option<PaneId>, edge: Edge) -> Availability {
        let Some(pane) = pane else {
            return Availability::Disabled(NEEDS_A_PANE);
        };
        let has_room = self.has_room_beside(Neighbour { pane, edge });
        Availability::disabled_unless(has_room, NO_ROOM_NOTE)
    }

    fn split_on_this_computer(&self, pane: Option<PaneId>, edge: Edge) -> Availability {
        if self.repeatable_login(pane).is_none() {
            return Availability::Hidden(NEEDS_A_SPLIT_TO_A_SERVER);
        }
        self.split(pane, edge)
    }

    fn focus_move(&self, pane: Option<PaneId>, towards: Edge) -> Availability {
        if !self.shares_its_tab(pane) {
            return Availability::Disabled(NEEDS_SEVERAL_PANES);
        }
        let neighbour = pane
            .zip(self.tab_of(pane))
            .and_then(|(pane, tab)| tab.splits.neighbour_of(pane, towards));
        Availability::disabled_unless(neighbour.is_some(), NO_PANE_ON_THAT_SIDE)
    }

    fn divider_move(&self, pane: Option<PaneId>, towards: Edge) -> Availability {
        if !self.shares_its_tab(pane) {
            return Availability::Disabled(NEEDS_SEVERAL_PANES);
        }
        let moved = pane
            .zip(self.tab_of(pane))
            .and_then(|(pane, tab)| tab.splits.with_moved_divider(pane, towards));
        Availability::disabled_unless(moved.is_some(), NO_DIVIDER_THAT_WAY)
    }

    fn worktree_split(&self, pane: Option<PaneId>, edge: Edge) -> Availability {
        if !self.is_in_repository(pane) {
            return Availability::Disabled(NEEDS_A_REPOSITORY);
        }
        self.split(pane, edge)
    }

    fn is_in_repository(&self, pane: Option<PaneId>) -> bool {
        pane.and_then(|pane| self.repository_of(pane)).is_some()
    }

    fn tab_of(&self, pane: Option<PaneId>) -> Option<&Tab> {
        self.workspace().tab_holding(pane?)
    }

    fn shares_its_tab(&self, pane: Option<PaneId>) -> bool {
        self.tab_of(pane)
            .is_some_and(|tab| tab.splits.has_several_panes())
    }
}
