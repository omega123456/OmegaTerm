use std::path::PathBuf;

use omegaterm_engine::contract::remembered_state::WorktreeGrouping;
use omegaterm_engine::contract::worktrees::{RemovalProblem, WorktreeLock, WorktreeState};

use crate::application::state::Application;
use crate::application::worktrees::list::{
    KeepReason, ProjectState, ProjectWorktrees, RowAction, RowState, WorktreeList, WorktreeRow,
};
use crate::application::worktrees::list_filter::{WorktreeFilter, WorktreeSection};
use crate::application::worktrees::texts::problem_text;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RowId {
    Worktree(PathBuf),
    Project(PathBuf),
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum RowMark {
    Clean,
    HasWork,
    Open,
    Checking,
    Waiting,
    Removing,
    RemovingSingle,
    BeingCreated,
    Locked,
    Missing,
    Unknown,
    Failed,
}

impl RowMark {
    pub const fn section(self) -> WorktreeSection {
        match self {
            Self::Clean | Self::Waiting | Self::Removing => WorktreeSection::Ready,
            Self::HasWork => WorktreeSection::HasWork,
            Self::Open => WorktreeSection::Open,
            Self::Checking => WorktreeSection::Checking,
            Self::RemovingSingle
            | Self::BeingCreated
            | Self::Locked
            | Self::Missing
            | Self::Unknown
            | Self::Failed => WorktreeSection::Other,
        }
    }
}

pub struct ListedRow {
    pub id: RowId,
    pub name: String,
    pub note: String,
    pub action: Option<&'static str>,
    pub mark: RowMark,
    matches_search: bool,
}

impl ListedRow {
    fn of_worktree(row: &WorktreeRow, project: &ProjectWorktrees, source: &Source<'_>) -> Self {
        let folder = &row.worktree.folder;
        let open = source.application.panes_in_working_copy(folder);
        let text = row.text(&open);
        let is_single_removal = source.application.is_removing_worktree(folder);
        let mark = worktree_mark(row, text.action, is_single_removal);
        let action = match text.action {
            Some(RowAction::Show(_)) => Some("Go to pane"),
            Some(RowAction::Remove) if mark == RowMark::HasWork => Some("Review…"),
            Some(RowAction::Remove) => Some("Remove…"),
            action => action.map(RowAction::label),
        };
        Self {
            id: RowId::Worktree(folder.clone()),
            name: row.worktree.shown_name(),
            note: text.note,
            action,
            mark,
            matches_search: source.list.shows_row(project, row),
        }
    }

    fn project_status(project: &ProjectWorktrees, list: &WorktreeList) -> Option<Self> {
        let (note, mark, action) = match project.state {
            ProjectState::Read(_) => return None,
            ProjectState::Reading => ("Reading project…".into(), RowMark::Checking, None),
            ProjectState::NotRead(problem) => (
                problem_text(problem).into(),
                RowMark::Failed,
                Some("Check again"),
            ),
        };
        Some(Self {
            id: RowId::Project(project.place.main_folder.clone()),
            name: project.place.project.clone(),
            note,
            action,
            mark,
            matches_search: list.shows_project(project),
        })
    }

    pub fn section(&self) -> WorktreeSection {
        self.mark.section()
    }
}

fn worktree_mark(row: &WorktreeRow, action: Option<RowAction>, is_single_removal: bool) -> RowMark {
    if matches!(action, Some(RowAction::Show(_))) {
        return RowMark::Open;
    }
    match &row.state {
        RowState::Checking => RowMark::Checking,
        RowState::BeingRemoved if is_single_removal => RowMark::RemovingSingle,
        RowState::BeingRemoved => RowMark::Removing,
        RowState::WaitingForRemoval => RowMark::Waiting,
        RowState::Kept(KeepReason::Open) => RowMark::Open,
        RowState::Kept(KeepReason::Git(problem)) => match problem {
            RemovalProblem::HasNewChanges(_) => RowMark::HasWork,
            RemovalProblem::Locked => RowMark::Locked,
            RemovalProblem::NoAnswer => RowMark::Unknown,
            RemovalProblem::Refused => RowMark::Failed,
        },
        RowState::Known(state) => known_mark(row, state),
    }
}

fn known_mark(row: &WorktreeRow, state: &WorktreeState) -> RowMark {
    match state {
        WorktreeState::Checked(contents) if contents.is_all_in_main() => RowMark::Clean,
        WorktreeState::Checked(_) => RowMark::HasWork,
        WorktreeState::FolderMissing => RowMark::Missing,
        WorktreeState::Unknown => RowMark::Unknown,
        WorktreeState::Locked if row.worktree.lock == Some(WorktreeLock::BeingMade) => {
            RowMark::BeingCreated
        }
        WorktreeState::Locked => RowMark::Locked,
    }
}

struct Source<'app> {
    application: &'app Application,
    list: &'app WorktreeList,
}

struct ListedProject {
    name: String,
    rows: Vec<ListedRow>,
}

pub struct ListedSection<'rows> {
    pub title: &'rows str,
    pub hint: Option<String>,
    pub rows: Vec<ViewRow<'rows>>,
}

pub struct ViewRow<'rows> {
    pub row: &'rows ListedRow,
    pub project: Option<&'rows str>,
}

#[derive(Default)]
pub struct ListedWorktrees {
    projects: Vec<ListedProject>,
}

impl ListedWorktrees {
    pub fn of(application: &Application) -> Self {
        let Some(list) = application.worktree_list() else {
            return Self::default();
        };
        let source = Source { application, list };
        let mut projects: Vec<_> = list
            .projects
            .iter()
            .map(|project| list_project(project, &source))
            .collect();
        projects.sort_by_cached_key(|project| project.name.to_lowercase());
        Self { projects }
    }

    pub fn count(&self, filter: WorktreeFilter) -> usize {
        self.projects
            .iter()
            .flat_map(|project| &project.rows)
            .filter(|row| filter.includes(row.section()))
            .count()
    }

    pub fn sections(
        &self,
        grouping: WorktreeGrouping,
        filter: WorktreeFilter,
    ) -> Vec<ListedSection<'_>> {
        match grouping {
            WorktreeGrouping::State => self.by_state(filter),
            WorktreeGrouping::Project => self.by_project(filter),
        }
    }

    fn by_state(&self, filter: WorktreeFilter) -> Vec<ListedSection<'_>> {
        WorktreeSection::ALL
            .into_iter()
            .filter(|section| filter.includes(*section))
            .filter_map(|section| self.in_state(section))
            .collect()
    }

    fn in_state(&self, section: WorktreeSection) -> Option<ListedSection<'_>> {
        let rows: Vec<_> = self
            .projects
            .iter()
            .flat_map(|project| {
                project
                    .rows
                    .iter()
                    .filter(move |row| row.matches_search && row.section() == section)
                    .map(|row| ViewRow {
                        row,
                        project: project_name_for(row, &project.name),
                    })
            })
            .collect();
        if rows.is_empty() {
            return None;
        }
        Some(ListedSection {
            title: section.label(),
            hint: section.hint().map(str::to_owned),
            rows,
        })
    }

    fn by_project(&self, filter: WorktreeFilter) -> Vec<ListedSection<'_>> {
        self.projects
            .iter()
            .filter_map(|project| project.section(filter))
            .collect()
    }
}

fn project_name_for<'name>(row: &ListedRow, name: &'name str) -> Option<&'name str> {
    matches!(row.id, RowId::Worktree(_)).then_some(name)
}

fn list_project(project: &ProjectWorktrees, source: &Source<'_>) -> ListedProject {
    let mut rows: Vec<_> = project
        .rows()
        .iter()
        .map(|row| ListedRow::of_worktree(row, project, source))
        .collect();
    rows.extend(ListedRow::project_status(project, source.list));
    rows.sort_by_cached_key(|row| (row.section(), row.name.to_lowercase()));
    ListedProject {
        name: project.place.project.clone(),
        rows,
    }
}

impl ListedProject {
    fn section(&self, filter: WorktreeFilter) -> Option<ListedSection<'_>> {
        let rows: Vec<_> = self
            .rows
            .iter()
            .filter(|row| row.matches_search && filter.includes(row.section()))
            .map(|row| ViewRow { row, project: None })
            .collect();
        if rows.is_empty() {
            return None;
        }
        let ready = rows
            .iter()
            .filter(|view| view.row.mark == RowMark::Clean)
            .count();
        let hint = (ready > 0).then(|| format!("{ready} ready to remove"));
        Some(ListedSection {
            title: &self.name,
            hint,
            rows,
        })
    }
}
