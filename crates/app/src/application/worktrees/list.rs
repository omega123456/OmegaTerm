use std::collections::HashSet;
use std::path::Path;

use gpui::Context;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::remembered_state::{RememberRequest, WorktreeGrouping};
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::worktrees::{
    CheckedWorktree, RepositoryPlace, WorktreeEntry, WorktreeEvent, WorktreeListRound,
    WorktreeProblem, WorktreeRequest,
};

use crate::application::counted::counted;
use crate::application::events::ApplicationEvent;
use crate::application::state::Application;
use crate::application::whereabouts::Whereabouts;

use super::clean_up::CleanUp;
use super::list_filter::WorktreeFilter;
use super::removing::RemovalTarget;

pub use super::list_project::{ProjectState, ProjectWorktrees};
pub use super::list_row::{KeepReason, RowAction, RowState, RowText, WorktreeRow};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum ListVisibility {
    Shown,
    Suspended,
    Closed,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WorktreeList {
    pub projects: Vec<ProjectWorktrees>,
    search: String,
    pub filter: WorktreeFilter,
    pub(super) clean_up_note: Option<String>,
    round: WorktreeListRound,
    pub(super) visibility: ListVisibility,
}

impl WorktreeList {
    fn new(round: WorktreeListRound, places: Vec<RepositoryPlace>) -> Self {
        Self {
            projects: places.into_iter().map(ProjectWorktrees::reading).collect(),
            search: String::new(),
            filter: WorktreeFilter::All,
            clean_up_note: None,
            round,
            visibility: ListVisibility::Shown,
        }
    }

    pub fn has_search(&self) -> bool {
        !self.search.is_empty()
    }

    pub fn shows_row(&self, project: &ProjectWorktrees, row: &WorktreeRow) -> bool {
        let name = row.worktree.shown_name();
        let project = &project.place.project;
        self.matches_name(&format!("{name} {project}"))
    }

    pub fn shows_project(&self, project: &ProjectWorktrees) -> bool {
        self.matches_project(project)
            || project
                .rows()
                .iter()
                .any(|row| self.shows_row(project, row))
    }

    fn matches_project(&self, project: &ProjectWorktrees) -> bool {
        self.matches_name(&project.place.project)
    }

    fn matches_name(&self, name: &str) -> bool {
        !self.has_search() || name.to_lowercase().contains(&self.search)
    }

    pub fn is_empty(&self) -> bool {
        self.projects
            .iter()
            .all(|project| project.rows().is_empty())
    }

    pub fn clean_up_note(&self) -> Option<&str> {
        self.clean_up_note.as_deref()
    }

    pub fn pending_count(&self) -> usize {
        self.rows()
            .filter(|row| row.state == RowState::Checking)
            .count()
    }

    pub fn count_text(&self) -> String {
        let total = self.rows().count();
        if self.has_search() {
            let shown = self.shown_count();
            return format!("{shown} of {}", counted(total, "worktree"));
        }
        let worktrees = counted(total, "worktree");
        let checking = self.pending_count();
        if checking > 0 {
            return format!("{worktrees}, {checking} still being checked");
        }
        worktrees
    }

    pub fn shown_count(&self) -> usize {
        self.projects
            .iter()
            .map(|project| {
                project
                    .rows()
                    .iter()
                    .filter(|row| self.shows_row(project, row))
                    .count()
            })
            .sum()
    }

    fn rows(&self) -> impl Iterator<Item = &WorktreeRow> {
        self.projects.iter().flat_map(ProjectWorktrees::rows)
    }

    fn rows_mut(&mut self) -> impl Iterator<Item = &mut WorktreeRow> {
        self.projects
            .iter_mut()
            .filter_map(ProjectWorktrees::rows_mut)
            .flatten()
    }

    pub(super) fn set_state(&mut self, folder: &Path, state: RowState) {
        if let Some(row) = self.rows_mut().find(|row| row.worktree.folder == folder) {
            row.change_state(state);
        }
    }

    pub(super) fn forget(&mut self, folder: &Path) {
        for rows in self
            .projects
            .iter_mut()
            .filter_map(ProjectWorktrees::rows_mut)
        {
            rows.retain(|row| row.worktree.folder != folder);
        }
    }

    fn reading_project(&mut self, folder: &Path) -> Option<&mut ProjectWorktrees> {
        self.projects.iter_mut().find(|project| {
            project.place.main_folder == folder && project.state == ProjectState::Reading
        })
    }
}

impl Application {
    pub fn worktree_list(&self) -> Option<&WorktreeList> {
        self.worktrees
            .list
            .as_ref()
            .filter(|list| list.visibility == ListVisibility::Shown)
    }

    fn local_repository_of(&self, pane: PaneId) -> Option<&RepositoryPlace> {
        let state = self.pane(pane)?;
        let is_here = !Whereabouts::of(state).is_elsewhere();
        state.repository.as_ref().filter(|_| is_here)
    }

    pub(super) fn open_repositories(&self) -> impl Iterator<Item = &RepositoryPlace> {
        self.workspace
            .all_panes()
            .into_iter()
            .filter_map(|pane| self.local_repository_of(pane))
    }

    pub fn has_worktree_projects(&self) -> bool {
        self.open_repositories().next().is_some()
    }

    fn worktree_projects(&self) -> Vec<RepositoryPlace> {
        let first = self
            .workspace
            .focused_pane()
            .and_then(|pane| self.local_repository_of(pane.id));
        let mut seen = HashSet::new();
        first
            .into_iter()
            .chain(self.open_repositories())
            .filter(|place| seen.insert(&place.main_folder))
            .cloned()
            .collect()
    }

    pub(crate) fn known_worktree_change_count(&self, pane: PaneId) -> Option<usize> {
        let place = self.local_repository_of(pane)?;
        place.worktree.as_ref()?;
        let pane = self.pane(pane)?;
        let list = self.worktrees.list.as_ref()?;
        let project = list
            .projects
            .iter()
            .find(|project| project.place.main_folder == place.main_folder)?;
        let mut rows = project
            .rows()
            .iter()
            .filter(|row| row.worktree.folder == place.folder);
        let row = rows.next()?;
        let is_one_matching_branch = rows.next().is_none() && row.worktree.branch == pane.branch;
        if !is_one_matching_branch {
            return None;
        }
        row.known_change_count()
    }

    pub(in crate::application) fn invalidate_worktree_count(&mut self, pane: PaneId) {
        let Some(folder) = self.repository_of(pane).map(|place| place.folder.clone()) else {
            return;
        };
        let Some(list) = &mut self.worktrees.list else {
            return;
        };
        for row in list.rows_mut().filter(|row| row.worktree.folder == folder) {
            row.invalidate_count();
        }
    }

    pub fn want_worktree_list(&mut self, cx: &mut Context<Self>) {
        if self.is_waiting_for_an_answer() {
            return;
        }
        let places = self.worktree_projects();
        if places.is_empty() {
            return;
        }
        self.worktrees.last_list_round += 1;
        let round = WorktreeListRound(self.worktrees.last_list_round);
        self.worktrees.list = Some(WorktreeList::new(round, places.clone()));
        self.request(Request::Worktrees(WorktreeRequest::ReadListsFor {
            round,
            places,
        }));
        cx.emit(ApplicationEvent::WorktreeListWanted);
        cx.notify();
    }

    pub(in crate::application) fn is_reading_worktree_list(
        &self,
        round: WorktreeListRound,
    ) -> bool {
        self.worktrees
            .list
            .as_ref()
            .is_some_and(|list| list.round == round && list.visibility != ListVisibility::Closed)
    }

    pub(in crate::application) fn receive_worktree_list_answer(
        &mut self,
        answer: WorktreeEvent,
        cx: &mut Context<Self>,
    ) {
        match answer {
            WorktreeEvent::ListRead { place, worktrees } => {
                self.read_project(&place, Ok(worktrees))
            }
            WorktreeEvent::ListNotRead { place, problem } => {
                self.read_project(&place, Err(problem))
            }
            WorktreeEvent::Checked(checked) => self.update_row_of_worktree(&checked),
            _ => return,
        }
        cx.notify();
    }

    fn read_project(
        &mut self,
        place: &RepositoryPlace,
        result: Result<Vec<WorktreeEntry>, WorktreeProblem>,
    ) {
        let open = self
            .open_repositories()
            .map(|place| place.folder.clone())
            .collect();
        let Some(list) = &mut self.worktrees.list else {
            return;
        };
        let Some(project) = list.reading_project(&place.main_folder) else {
            return;
        };
        match result {
            Ok(worktrees) => project.read(worktrees, &open),
            Err(problem) => project.state = ProjectState::NotRead(problem),
        }
        let removal = &self.worktrees.being_removed;
        let clean_up = self.worktrees.clean_up.as_ref();
        for row in project.rows_mut().into_iter().flatten() {
            apply_removal_progress(row, removal, clean_up);
        }
    }

    pub fn search_worktrees(&mut self, search: &str, cx: &mut Context<Self>) {
        if let Some(list) = &mut self.worktrees.list {
            list.search = search.trim().to_lowercase();
            cx.notify();
        }
    }

    pub fn filter_worktrees(&mut self, filter: WorktreeFilter, cx: &mut Context<Self>) {
        if let Some(list) = &mut self.worktrees.list {
            list.filter = filter;
            cx.notify();
        }
    }

    pub fn group_worktrees(&mut self, grouping: WorktreeGrouping, cx: &mut Context<Self>) {
        if self.remembered.worktree_grouping == grouping {
            return;
        }
        self.remembered.worktree_grouping = grouping;
        self.request(Request::Remember(RememberRequest::WorktreeGrouping(
            grouping,
        )));
        cx.notify();
    }

    pub fn retry_worktree_project(&mut self, main_folder: &Path, cx: &mut Context<Self>) {
        let place = self
            .open_repositories()
            .find(|place| place.main_folder == main_folder)
            .cloned();
        let Some(place) = place else {
            return;
        };
        let Some(list) = &mut self.worktrees.list else {
            return;
        };
        if list.visibility != ListVisibility::Shown {
            return;
        }
        let Some(project) = list.projects.iter_mut().find(|project| {
            project.place.main_folder == main_folder
                && matches!(project.state, ProjectState::NotRead(_))
        }) else {
            return;
        };
        project.state = ProjectState::Reading;
        let round = list.round;
        self.request(Request::Worktrees(WorktreeRequest::RetryListFor {
            round,
            place,
        }));
        cx.notify();
    }

    pub(super) fn stop_reading_worktree_list(&mut self) {
        let Some(list) = &mut self.worktrees.list else {
            return;
        };
        if list.visibility != ListVisibility::Closed {
            list.visibility = ListVisibility::Closed;
            self.request(Request::Worktrees(WorktreeRequest::StopReadingLists));
        }
    }

    pub fn close_worktree_list(&mut self, cx: &mut Context<Self>) {
        self.stop_reading_worktree_list();
        self.give_keyboard_back(cx);
        cx.notify();
    }

    pub(in crate::application) fn bring_worktree_list_back(&mut self, cx: &mut Context<Self>) {
        let is_question_open = self.question.is_some();
        let resting = self.worktrees.list.as_mut();
        let Some(list) = resting
            .filter(|list| !is_question_open && list.visibility == ListVisibility::Suspended)
        else {
            return;
        };
        list.visibility = ListVisibility::Shown;
        cx.emit(ApplicationEvent::WorktreeListBack);
    }

    pub fn use_row_of_worktree(&mut self, folder: &Path, cx: &mut Context<Self>) {
        let Some(list) = self.worktree_list() else {
            return;
        };
        let open_panes = self.panes_in_working_copy(folder);
        let Some(row) = list
            .projects
            .iter()
            .find_map(|project| action_in(project, folder, &open_panes))
        else {
            return;
        };
        let ListedAction { action, target } = row;
        match action {
            RowAction::Show(pane) => self.leave_list_for_pane(pane, cx),
            RowAction::Remove | RowAction::Forget => self.check_before_removing(target),
            RowAction::CheckAgain => {
                self.set_row_of_worktree(folder, RowState::Checking);
                self.request_check(&target);
            }
        }
        cx.notify();
    }

    fn leave_list_for_pane(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        self.stop_reading_worktree_list();
        self.worktrees.list = None;
        cx.emit(ApplicationEvent::WorktreeDialogDone);
        self.focus_pane(pane, cx);
    }

    pub(super) fn set_row_of_worktree(&mut self, folder: &Path, state: RowState) {
        if let Some(list) = &mut self.worktrees.list {
            list.set_state(folder, state);
        }
    }

    pub(crate) fn is_removing_worktree(&self, folder: &Path) -> bool {
        self.worktrees
            .being_removed
            .iter()
            .any(|target| target.worktree.folder == folder)
    }

    pub(super) fn update_row_of_worktree(&mut self, checked: &CheckedWorktree) {
        let folder = &checked.worktree.folder;
        if self.is_removing_worktree(folder) {
            return;
        }
        let Some(list) = &mut self.worktrees.list else {
            return;
        };
        if let Some(row) = list.rows_mut().find(|row| row.worktree.folder == *folder) {
            row.receive_check(checked);
        }
    }
}

fn apply_removal_progress(
    row: &mut WorktreeRow,
    manual: &[RemovalTarget],
    clean_up: Option<&CleanUp>,
) {
    let folder = row.worktree.folder.as_path();
    let progress = clean_up.and_then(|clean_up| clean_up.state_of(folder));
    let is_being_removed = manual.iter().any(|target| target.worktree.folder == folder);
    let state = progress.or(is_being_removed.then_some(RowState::BeingRemoved));
    if let Some(state) = state {
        row.change_state(state);
    }
}

struct ListedAction {
    action: RowAction,
    target: RemovalTarget,
}

fn action_in(
    project: &ProjectWorktrees,
    folder: &Path,
    open_panes: &[PaneId],
) -> Option<ListedAction> {
    let row = project
        .rows()
        .iter()
        .find(|row| row.worktree.folder == folder)?;
    Some(ListedAction {
        action: row.text(open_panes).action?,
        target: RemovalTarget {
            main_folder: project.place.main_folder.clone(),
            worktree: row.worktree.clone(),
        },
    })
}
