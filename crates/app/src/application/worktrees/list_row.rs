use std::time::{Duration, Instant};

use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::worktrees::{
    CheckedWorktree, WorktreeContents, WorktreeEntry, WorktreeLock, WorktreeState,
};

use crate::application::counted::counted;

const OVERVIEW_COUNT_LIFETIME: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, Debug, PartialEq)]
enum CountFreshness {
    AwaitingCheck,
    CheckedAt(Instant),
    Invalidated,
}

impl CountFreshness {
    fn is_current(self) -> bool {
        match self {
            Self::CheckedAt(when) => when.elapsed() < OVERVIEW_COUNT_LIFETIME,
            Self::AwaitingCheck | Self::Invalidated => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct WorktreeRow {
    pub worktree: WorktreeEntry,
    pub state: RowState,
    count_freshness: CountFreshness,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RowState {
    Checking,
    Known(WorktreeState),
    BeingRemoved,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RowAction {
    Show(PaneId),
    Remove,
    Forget,
    CheckAgain,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RowText {
    pub note: String,
    pub action: Option<RowAction>,
}

impl RowAction {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Show(_) => "Show it",
            Self::Remove => "Remove",
            Self::Forget => "Forget",
            Self::CheckAgain => "Check again",
        }
    }
}

impl WorktreeRow {
    pub(super) const fn checking(worktree: WorktreeEntry) -> Self {
        Self {
            worktree,
            state: RowState::Checking,
            count_freshness: CountFreshness::AwaitingCheck,
        }
    }

    pub(super) fn change_state(&mut self, state: RowState) {
        self.count_freshness = match state {
            RowState::Checking => CountFreshness::AwaitingCheck,
            _ => CountFreshness::Invalidated,
        };
        self.state = state;
    }

    pub(super) const fn invalidate_count(&mut self) {
        self.count_freshness = CountFreshness::Invalidated;
    }

    pub(super) fn known_change_count(&self) -> Option<usize> {
        match &self.state {
            RowState::Known(WorktreeState::Checked(contents))
                if self.count_freshness.is_current() =>
            {
                Some(contents.changed_files.len())
            }
            _ => None,
        }
    }

    pub(super) fn receive_check(&mut self, checked: &CheckedWorktree) {
        let is_unambiguous = self.worktree == checked.worktree
            && self.count_freshness == CountFreshness::AwaitingCheck;
        let is_checked = matches!(checked.state, WorktreeState::Checked(_));
        self.count_freshness = match is_unambiguous && is_checked {
            true => CountFreshness::CheckedAt(Instant::now()),
            false => CountFreshness::Invalidated,
        };
        self.state = RowState::Known(checked.state.clone());
    }

    pub fn text(&self, open_panes: &[PaneId]) -> RowText {
        if self.state == RowState::BeingRemoved {
            return waits("Removing\u{2026}");
        }
        if let Some(pane) = open_panes.first() {
            return RowText {
                note: "Open".into(),
                action: Some(RowAction::Show(*pane)),
            };
        }
        match &self.state {
            RowState::BeingRemoved => waits("Removing\u{2026}"),
            RowState::Checking => waits("Checking\u{2026}"),
            RowState::Known(state) => self.text_of_state(state),
        }
    }

    fn text_of_state(&self, state: &WorktreeState) -> RowText {
        match state {
            WorktreeState::Checked(contents) => RowText {
                note: summary_of(contents),
                action: Some(RowAction::Remove),
            },
            WorktreeState::FolderMissing => RowText {
                note: "Folder missing".into(),
                action: Some(RowAction::Forget),
            },
            WorktreeState::Locked if self.worktree.lock == Some(WorktreeLock::BeingMade) => {
                waits("Being created")
            }
            WorktreeState::Locked => waits("Locked by git. Unlock it in a shell first."),
            WorktreeState::Unknown => RowText {
                note: "Git didn't answer".into(),
                action: Some(RowAction::CheckAgain),
            },
        }
    }
}

fn waits(note: &str) -> RowText {
    RowText {
        note: note.into(),
        action: None,
    }
}

fn summary_of(contents: &WorktreeContents) -> String {
    let changed_files = contents.changed_files.len();
    if changed_files > 0 {
        return counted(changed_files, "changed file");
    }
    if contents.commits_on_no_branch > 0 {
        let commits = counted(contents.commits_on_no_branch, "commit");
        return format!("{commits} on no branch");
    }
    let main = &contents.main_name;
    if contents.commits_not_in_main > 0 {
        let commits = counted(contents.commits_not_in_main, "commit");
        return format!("Clean, {commits} not in {main}");
    }
    format!("Clean, everything in {main}")
}
