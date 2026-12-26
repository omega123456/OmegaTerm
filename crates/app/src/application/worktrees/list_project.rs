use std::collections::HashSet;
use std::path::PathBuf;

use omegaterm_engine::contract::worktrees::{RepositoryPlace, WorktreeEntry, WorktreeProblem};

use super::list_row::WorktreeRow;

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectWorktrees {
    pub place: RepositoryPlace,
    pub state: ProjectState,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ProjectState {
    Reading,
    Read(Vec<WorktreeRow>),
    NotRead(WorktreeProblem),
}

impl ProjectWorktrees {
    pub(super) const fn reading(place: RepositoryPlace) -> Self {
        Self {
            place,
            state: ProjectState::Reading,
        }
    }

    pub fn rows(&self) -> &[WorktreeRow] {
        match &self.state {
            ProjectState::Read(rows) => rows,
            ProjectState::Reading | ProjectState::NotRead(_) => &[],
        }
    }

    pub(super) fn rows_mut(&mut self) -> Option<&mut Vec<WorktreeRow>> {
        match &mut self.state {
            ProjectState::Read(rows) => Some(rows),
            ProjectState::Reading | ProjectState::NotRead(_) => None,
        }
    }

    pub(super) fn read(
        &mut self,
        worktrees: Vec<WorktreeEntry>,
        open_worktrees: &HashSet<PathBuf>,
    ) {
        let mut rows: Vec<_> = worktrees
            .into_iter()
            .filter(|worktree| !worktree.is_main)
            .map(WorktreeRow::checking)
            .collect();
        rows.sort_by_cached_key(|row| row_order(row, open_worktrees));
        self.state = ProjectState::Read(rows);
    }
}

#[derive(Eq, Ord, PartialEq, PartialOrd)]
struct RowOrder {
    group: RowGroup,
    name: String,
}

#[derive(Eq, Ord, PartialEq, PartialOrd)]
enum RowGroup {
    MayBeRemoved,
    Open,
    Locked,
}

fn row_order(row: &WorktreeRow, open_worktrees: &HashSet<PathBuf>) -> RowOrder {
    let group = group_of(&row.worktree, open_worktrees);
    RowOrder {
        group,
        name: row.worktree.shown_name().to_lowercase(),
    }
}

fn group_of(worktree: &WorktreeEntry, open_worktrees: &HashSet<PathBuf>) -> RowGroup {
    if worktree.lock.is_some() {
        return RowGroup::Locked;
    }
    if open_worktrees.contains(&worktree.folder) {
        return RowGroup::Open;
    }
    RowGroup::MayBeRemoved
}
