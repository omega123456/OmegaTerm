use std::collections::{HashSet, VecDeque};
use std::path::Path;

use gpui::Context;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::worktrees::{BranchEnd, WantedRemoval, WorktreeRequest};

use crate::application::counted::counted;
use crate::application::state::Application;

use super::clean_up_question::{CleanProject, CleanWorktrees};
use super::list::{KeepReason, ProjectWorktrees, RowState, WorktreeList, WorktreeRow};
use super::list_filter::WorktreeSection;
use super::removing::{NotRemovedWorktree, RemovedWorktree};

pub(super) struct CleanUp {
    waiting: VecDeque<WantedRemoval>,
    removing: Option<WantedRemoval>,
    results: CleanUpResults,
}

impl CleanUp {
    fn new(worktrees: CleanWorktrees) -> Self {
        let deletes_branch = worktrees.deletes_branches;
        let waiting = worktrees
            .projects
            .into_iter()
            .flat_map(|project| {
                project
                    .worktrees
                    .into_iter()
                    .map(move |worktree| WantedRemoval {
                        main_folder: project.main_folder.clone(),
                        worktree,
                        panes: Vec::new(),
                        is_forced: false,
                        deletes_branch,
                    })
            })
            .collect();
        Self {
            waiting,
            removing: None,
            results: CleanUpResults::default(),
        }
    }

    fn next_for(
        &mut self,
        mut can_start: impl FnMut(&WantedRemoval) -> bool,
    ) -> Option<WantedRemoval> {
        let waiting = &mut self.waiting;
        let results = &mut self.results;
        std::iter::from_fn(|| waiting.pop_front()).find(|wanted| {
            let can_remove = can_start(wanted);
            results.kept += usize::from(!can_remove);
            can_remove
        })
    }

    fn with_removal(mut self, wanted: WantedRemoval) -> Self {
        self.removing = Some(wanted);
        self
    }

    fn after(mut self, outcome: CleanUpOutcome) -> Self {
        self.results.record(outcome);
        self.removing = None;
        self
    }

    fn is_removing(&self, wanted: &WantedRemoval) -> bool {
        self.removing.as_ref() == Some(wanted)
    }

    pub(super) fn state_of(&self, folder: &Path) -> Option<RowState> {
        let is_there = |wanted: &WantedRemoval| wanted.worktree.folder == folder;
        if self.removing.as_ref().is_some_and(is_there) {
            return Some(RowState::BeingRemoved);
        }
        self.waiting
            .iter()
            .any(is_there)
            .then_some(RowState::WaitingForRemoval)
    }
}

#[derive(Default)]
struct CleanUpResults {
    removed: usize,
    kept: usize,
    branches_kept_by_git: usize,
}

enum CleanUpOutcome {
    Removed(BranchEnd),
    Kept,
}

impl CleanUpResults {
    fn record(&mut self, outcome: CleanUpOutcome) {
        match outcome {
            CleanUpOutcome::Removed(BranchEnd::KeptByGit) => {
                self.removed += 1;
                self.branches_kept_by_git += 1;
            }
            CleanUpOutcome::Removed(_) => self.removed += 1,
            CleanUpOutcome::Kept => self.kept += 1,
        }
    }

    fn note(&self) -> String {
        let removed = counted(self.removed, "worktree");
        let mut note = format!("{removed} removed");
        if self.kept > 0 {
            note.push_str(&format!(", {} kept", self.kept));
        }
        if self.branches_kept_by_git == 1 {
            note.push_str(". git kept 1 branch, because its work isn't merged.");
        }
        if self.branches_kept_by_git > 1 {
            note.push_str(&format!(
                ". git kept {} branches, because their work isn't merged.",
                self.branches_kept_by_git
            ));
        }
        note
    }
}

struct CleanRows<'app> {
    application: &'app Application,
    list: &'app WorktreeList,
    open_folders: HashSet<&'app Path>,
}

impl<'app> CleanRows<'app> {
    fn of(application: &'app Application) -> Option<Self> {
        if application.worktrees.clean_up.is_some() {
            return None;
        }
        let list = application.worktree_list()?;
        let open_folders = application
            .open_repositories()
            .map(|place| place.folder.as_path())
            .collect();
        Some(Self {
            application,
            list,
            open_folders,
        })
    }

    fn in_project<'rows>(
        &'rows self,
        project: &'rows ProjectWorktrees,
    ) -> impl Iterator<Item = &'rows WorktreeRow> {
        project.rows().iter().filter(|row| self.is_eligible(row))
    }

    fn is_eligible(&self, row: &WorktreeRow) -> bool {
        let folder = row.worktree.folder.as_path();
        let is_in_use =
            self.open_folders.contains(folder) || self.application.is_removing_worktree(folder);
        row.can_remove_in_bulk() && !is_in_use
    }

    fn hidden_count(&self) -> usize {
        if !self.list.filter.includes(WorktreeSection::Ready) {
            return self.count();
        }
        self.list
            .projects
            .iter()
            .map(|project| self.hidden_in(project))
            .sum()
    }

    fn hidden_in(&self, project: &ProjectWorktrees) -> usize {
        self.in_project(project)
            .filter(|row| !self.list.shows_row(project, row))
            .count()
    }

    fn clean_project(&self, project: &ProjectWorktrees) -> Option<CleanProject> {
        let worktrees = self
            .in_project(project)
            .map(|row| row.worktree.clone())
            .collect();
        CleanProject::with_worktrees(&project.place, worktrees)
    }

    fn count(&self) -> usize {
        self.list
            .projects
            .iter()
            .map(|project| self.in_project(project).count())
            .sum()
    }

    fn selection(&self) -> Option<CleanWorktrees> {
        let projects = self
            .list
            .projects
            .iter()
            .filter_map(|project| self.clean_project(project))
            .collect();
        let hidden = self.hidden_count();
        CleanWorktrees::from_projects(
            projects,
            (hidden > 0).then_some(hidden),
            self.list.pending_count(),
        )
    }
}

pub struct CleanUpProgress {
    pub current: usize,
    pub total: usize,
}

impl Application {
    pub fn clean_up_progress(&self) -> Option<CleanUpProgress> {
        let clean_up = self.worktrees.clean_up.as_ref()?;
        let current = clean_up.results.removed + clean_up.results.kept + 1;
        Some(CleanUpProgress {
            current,
            total: current + clean_up.waiting.len(),
        })
    }

    pub fn hidden_clean_worktree_count(&self) -> usize {
        CleanRows::of(self).map_or(0, |rows| rows.hidden_count())
    }

    pub fn clean_worktree_count(&self) -> usize {
        CleanRows::of(self).map_or(0, |rows| rows.count())
    }

    pub fn ask_to_remove_clean_worktrees(&mut self, cx: &mut Context<Self>) {
        let selection = CleanRows::of(self).and_then(|rows| rows.selection());
        if let Some(selection) = selection {
            self.ask(selection.question(), cx);
        }
    }

    pub(in crate::application) fn start_clean_up(
        &mut self,
        selection: CleanWorktrees,
        cx: &mut Context<Self>,
    ) {
        if self.worktrees.clean_up.is_some() {
            return;
        }
        if let Some(list) = &mut self.worktrees.list {
            list.clean_up_note = None;
        }
        let clean_up = CleanUp::new(selection);
        for wanted in &clean_up.waiting {
            self.set_row_of_worktree(&wanted.worktree.folder, RowState::WaitingForRemoval);
        }
        self.continue_clean_up(clean_up, cx);
    }

    fn continue_clean_up(&mut self, mut clean_up: CleanUp, cx: &mut Context<Self>) {
        let Some(wanted) = clean_up.next_for(|wanted| self.worktree_is_closed(wanted)) else {
            self.finish_clean_up(clean_up.results, cx);
            return;
        };
        self.set_row_of_worktree(&wanted.worktree.folder, RowState::BeingRemoved);
        self.worktrees.clean_up = Some(clean_up.with_removal(wanted.clone()));
        self.request(Request::Worktrees(WorktreeRequest::RemoveIfAllInMain(
            wanted,
        )));
        cx.notify();
    }

    fn finish_clean_up(&mut self, results: CleanUpResults, cx: &mut Context<Self>) {
        let note = results.note();
        if let Some(list) = &mut self.worktrees.list {
            list.clean_up_note = Some(note.clone());
        }
        self.show_note(note, cx);
    }

    fn worktree_is_closed(&mut self, wanted: &WantedRemoval) -> bool {
        let folder = &wanted.worktree.folder;
        if self.panes_in_working_copy(folder).is_empty() {
            return true;
        }
        self.set_row_of_worktree(folder, RowState::Kept(KeepReason::Open));
        false
    }

    pub(super) fn note_clean_removal(
        &mut self,
        removed: &RemovedWorktree,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(clean_up) = self.take_clean_removal(&removed.wanted) else {
            return false;
        };
        if let Some(list) = &mut self.worktrees.list {
            list.forget(&removed.wanted.worktree.folder);
        }
        self.continue_clean_up(clean_up.after(CleanUpOutcome::Removed(removed.branch)), cx);
        true
    }

    pub(super) fn note_clean_worktree_kept(
        &mut self,
        not_removed: &NotRemovedWorktree,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(clean_up) = self.take_clean_removal(&not_removed.wanted) else {
            return false;
        };
        let kept = KeepReason::Git(not_removed.problem.clone());
        self.set_row_of_worktree(&not_removed.wanted.worktree.folder, RowState::Kept(kept));
        self.continue_clean_up(clean_up.after(CleanUpOutcome::Kept), cx);
        true
    }

    fn take_clean_removal(&mut self, wanted: &WantedRemoval) -> Option<CleanUp> {
        self.worktrees
            .clean_up
            .take_if(|clean_up| clean_up.is_removing(wanted))
    }
}
