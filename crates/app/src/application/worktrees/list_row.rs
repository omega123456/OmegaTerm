use std::time::{Duration, Instant};

use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::worktrees::{
    CheckedWorktree, RemovalProblem, WorktreeContents, WorktreeEntry, WorktreeLock, WorktreeState,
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
    WaitingForRemoval,
    BeingRemoved,
    Kept(KeepReason),
}

#[derive(Clone, Debug, PartialEq)]
pub enum KeepReason {
    Open,
    Git(RemovalProblem),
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

    pub(super) fn can_remove_in_bulk(&self) -> bool {
        let has_removable_folder = !self.worktree.is_folder_missing && self.worktree.lock.is_none();
        let is_clean = matches!(&self.state, RowState::Known(WorktreeState::Checked(contents)) if contents.is_all_in_main());
        has_removable_folder && is_clean
    }

    pub(super) fn receive_check(&mut self, checked: &CheckedWorktree) {
        let keeps_its_state = matches!(
            self.state,
            RowState::WaitingForRemoval | RowState::BeingRemoved | RowState::Kept(_)
        );
        if keeps_its_state {
            return;
        }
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
        match &self.state {
            RowState::WaitingForRemoval => waits("Waiting…"),
            RowState::BeingRemoved => waits("Removing…"),
            RowState::Kept(KeepReason::Open) => kept_open(open_panes),
            _ if !open_panes.is_empty() => open_row(open_panes[0], "Open"),
            RowState::Checking => waits("Checking\u{2026}"),
            RowState::Known(state) => self.text_of_state(state),
            RowState::Kept(KeepReason::Git(problem)) => kept_by_git(problem),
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

fn open_row(pane: PaneId, note: &str) -> RowText {
    RowText {
        note: note.into(),
        action: Some(RowAction::Show(pane)),
    }
}

fn kept_open(open_panes: &[PaneId]) -> RowText {
    let note = "Kept because it is open";
    match open_panes.first() {
        Some(pane) => open_row(*pane, note),
        None => retry(note),
    }
}

fn kept_by_git(problem: &RemovalProblem) -> RowText {
    match problem {
        RemovalProblem::HasNewChanges(contents) => RowText {
            note: format!("Kept: {}", summary_of(contents)),
            action: Some(RowAction::Remove),
        },
        RemovalProblem::Locked => waits("Kept because git locked it"),
        RemovalProblem::NoAnswer => retry("Kept because git could not tell whether it was clean"),
        RemovalProblem::Refused => retry("Kept because git refused to remove it"),
    }
}

fn retry(note: &str) -> RowText {
    RowText {
        note: note.into(),
        action: Some(RowAction::CheckAgain),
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
    if contents.has_submodules {
        return "Contains submodules".into();
    }
    let main = &contents.main_name;
    if contents.commits_not_in_main > 0 {
        let commits = counted(contents.commits_not_in_main, "commit");
        return format!("Clean, {commits} not in {main}");
    }
    format!("Clean, everything in {main}")
}
