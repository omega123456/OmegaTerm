mod clean_up;
pub mod clean_up_question;
pub mod folder_notice;
pub mod list;
pub mod list_filter;
mod list_project;
mod list_row;
pub mod making;
pub mod name_answer;
mod opening;
pub mod removal_question;
pub mod removing;
pub mod shown;
pub mod texts;

use std::path::Path;

use gpui::Context;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::worktrees::{RepositoryPlace, WorktreeEvent};

use self::clean_up::CleanUp;
use self::list::{ListVisibility, WorktreeList};
use self::making::{WorktreeToMake, WorktreeWish};
use self::removing::{NotRemovedWorktree, RemovalTarget, RemovedWorktree};
use self::texts::problem_text;
use super::state::Application;

#[derive(Default)]
pub struct WorktreeWork {
    wish: Option<WorktreeWish>,
    to_make: Option<WorktreeToMake>,
    to_check: Option<RemovalTarget>,
    being_removed: Vec<RemovalTarget>,
    clean_up: Option<CleanUp>,
    list: Option<WorktreeList>,
    last_list_round: u64,
}

impl WorktreeWork {
    pub(super) const fn is_cleaning_up(&self) -> bool {
        self.clean_up.is_some()
    }

    pub fn has_dialog(&self) -> bool {
        let shows_list = self
            .list
            .as_ref()
            .is_some_and(|list| list.visibility == ListVisibility::Shown);
        self.to_make.is_some() || shows_list
    }
}

impl Application {
    pub fn repository_of(&self, pane: PaneId) -> Option<&RepositoryPlace> {
        self.pane(pane)?.repository.as_ref()
    }

    pub fn panes_in_working_copy(&self, folder: &Path) -> Vec<PaneId> {
        let is_there = |pane: &PaneId| {
            let place = self.repository_of(*pane);
            place.is_some_and(|place| place.folder == folder)
        };
        let panes = self.workspace.all_panes();
        panes.into_iter().filter(is_there).collect()
    }

    pub(super) fn receive_from_worktrees(&mut self, event: WorktreeEvent, cx: &mut Context<Self>) {
        match event {
            WorktreeEvent::OverviewRead(overview) => self.use_worktree_overview(overview, cx),
            WorktreeEvent::OverviewNotRead { place, problem }
                if self.forget_worktree_wish_for(&place) =>
            {
                self.show_note(problem_text(problem), cx);
            }
            WorktreeEvent::Created { wanted, worktree } if self.is_making_worktree(&wanted) => {
                self.note_failed_hook(&worktree, cx);
                self.open_and_finish(&worktree.folder, cx);
            }
            WorktreeEvent::Created { wanted, .. } => {
                let name = &wanted.name;
                self.show_note(format!("{name} was ready before it could be cancelled"), cx);
            }
            WorktreeEvent::NotCreated { wanted, problem } if self.is_making_worktree(&wanted) => {
                self.note_worktree_problem(problem, cx);
            }
            WorktreeEvent::NotCreated { .. } | WorktreeEvent::OverviewNotRead { .. } => {}
            WorktreeEvent::ListRead { .. } | WorktreeEvent::ListNotRead { .. } => {}
            WorktreeEvent::Checked(checked) => self.use_checked_worktree(checked, cx),
            WorktreeEvent::Removed { wanted, branch } => {
                self.note_removed_worktree(&RemovedWorktree { wanted, branch }, cx);
            }
            WorktreeEvent::NotRemoved { wanted, problem } => {
                self.explain_kept_worktree(NotRemovedWorktree { wanted, problem }, cx);
            }
        }
    }
}
