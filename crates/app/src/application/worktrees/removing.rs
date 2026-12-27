use std::path::{Path, PathBuf};

use gpui::Context;
use omegaterm_engine::contract::identifiers::{PaneId, TabId};
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::worktrees::{
    BranchEnd, CheckedWorktree, RemovalProblem, WantedRemoval, WorktreeContents, WorktreeEntry,
    WorktreeRequest, WorktreeState,
};

use crate::application::questions::{Question, QuestionKind};
use crate::application::state::Application;

use super::list::{ListVisibility, RowState};
use super::removal_question::{KeptWorktree, RemovalQuestion};

const KEPT_NOTE: &str = "The worktree and its branch stay on disk.";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RemovalTarget {
    pub main_folder: PathBuf,
    pub worktree: WorktreeEntry,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AgreedRemoval {
    pub target: RemovalTarget,
    pub is_forced: bool,
    pub deletes_branch: bool,
}

impl Application {
    pub fn is_in_worktree(&self, pane: PaneId) -> bool {
        self.worktree_folder_of(pane).is_some()
    }

    fn worktree_folder_of(&self, pane: PaneId) -> Option<&Path> {
        let place = self.repository_of(pane)?;
        place.worktree.as_ref().map(|_| place.folder.as_path())
    }

    pub fn is_tab_in_one_worktree(&self, tab: TabId) -> bool {
        let Some(tab) = self.workspace.tab(tab) else {
            return false;
        };
        let expected = self.worktree_folder_of(tab.focused_pane);
        let panes = tab.splits.pane_ids();
        let has_same_folder = |pane: &PaneId| self.worktree_folder_of(*pane) == expected;
        expected.is_some() && panes.iter().all(has_same_folder)
    }

    pub(in crate::application) fn note_about_worktrees(&self, panes: &[PaneId]) -> Vec<String> {
        let is_any_in_worktree = panes.iter().any(|pane| self.is_in_worktree(*pane));
        is_any_in_worktree
            .then(|| KEPT_NOTE.into())
            .into_iter()
            .collect()
    }

    pub fn want_worktree_removed(&mut self, pane: PaneId) {
        let place = self.repository_of(pane).cloned();
        let Some(place) = place.filter(|place| place.worktree.is_some()) else {
            return;
        };
        self.check_before_removing(RemovalTarget {
            main_folder: place.main_folder,
            worktree: WorktreeEntry {
                folder: place.folder,
                branch: None,
                is_main: false,
                lock: None,
                is_folder_missing: false,
            },
        });
    }

    pub(in crate::application) fn check_before_removing(&mut self, target: RemovalTarget) {
        self.request_check(&target);
        self.worktrees.to_check = Some(target);
    }

    pub(super) fn request_check(&self, target: &RemovalTarget) {
        self.request(Request::Worktrees(WorktreeRequest::Check {
            main_folder: target.main_folder.clone(),
            worktree: target.worktree.clone(),
        }));
    }

    pub(super) fn use_checked_worktree(
        &mut self,
        checked: CheckedWorktree,
        cx: &mut Context<Self>,
    ) {
        self.update_row_of_worktree(&checked);
        cx.notify();
        let folder = &checked.worktree.folder;
        let to_check = &mut self.worktrees.to_check;
        let Some(target) = to_check.take_if(|target| target.worktree.folder == *folder) else {
            return;
        };
        let target = RemovalTarget {
            main_folder: target.main_folder,
            worktree: checked.worktree,
        };
        if self.has_another_dialog() {
            return;
        }
        match checked.state {
            WorktreeState::Checked(contents) => {
                self.ask_before_removing(ContentsToLose { target, contents }, cx);
            }
            WorktreeState::FolderMissing => self.forget_worktree(target, cx),
            WorktreeState::Locked => self.explain(KeptWorktree::locked(target), cx),
            WorktreeState::Unknown => self.explain(KeptWorktree::unknown(target), cx),
        }
    }

    fn has_another_dialog(&self) -> bool {
        self.is_waiting_for_an_answer() && self.worktree_list().is_none()
    }

    fn ask_before_removing(&mut self, to_lose: ContentsToLose, cx: &mut Context<Self>) {
        let panes = self.panes_in_working_copy(&to_lose.target.worktree.folder);
        let closing = self.question_before_stopping(&panes);
        let stopped = closing
            .as_ref()
            .map(|closing| self.stopped_programs(closing));
        let question = RemovalQuestion {
            target: to_lose.target,
            contents: to_lose.contents,
            open_panes: panes.len(),
            stopped_text: closing.map(|closing| closing.summary()),
        };
        self.ask(
            Question {
                stopped: stopped.unwrap_or_default(),
                ..question.asked()
            },
            cx,
        );
    }

    fn forget_worktree(&mut self, target: RemovalTarget, cx: &mut Context<Self>) {
        let is_open = !self
            .panes_in_working_copy(&target.worktree.folder)
            .is_empty();
        if is_open {
            let contents = WorktreeContents::default();
            self.ask_before_removing(ContentsToLose { target, contents }, cx);
            return;
        }
        let agreed = AgreedRemoval {
            target,
            is_forced: false,
            deletes_branch: false,
        };
        self.remove_worktree(agreed, cx);
    }

    fn explain(&mut self, kept: KeptWorktree, cx: &mut Context<Self>) {
        self.ask(kept.explained(), cx);
    }

    pub(in crate::application) fn remove_worktree(
        &mut self,
        agreed: AgreedRemoval,
        cx: &mut Context<Self>,
    ) {
        let AgreedRemoval {
            target,
            is_forced,
            deletes_branch,
        } = agreed;
        let folder = &target.worktree.folder;
        let panes = self.panes_in_working_copy(folder);
        self.set_row_of_worktree(folder, RowState::BeingRemoved);
        if !panes.is_empty() {
            self.take_step(self.workspace.close_for_good(&panes), cx);
        }
        let name = target.worktree.shown_name();
        self.show_note(format!("Removing {name}"), cx);
        self.request(Request::Worktrees(WorktreeRequest::Remove(WantedRemoval {
            main_folder: target.main_folder.clone(),
            worktree: target.worktree.clone(),
            panes,
            is_forced,
            deletes_branch,
        })));
        self.worktrees.being_removed.push(target);
    }

    pub(super) fn note_removed_worktree(
        &mut self,
        removed: &RemovedWorktree,
        cx: &mut Context<Self>,
    ) {
        if self.note_clean_removal(removed, cx) {
            return;
        }
        let worktree = &removed.wanted.worktree;
        self.forget_removal_of(&worktree.folder);
        if let Some(list) = &mut self.worktrees.list {
            list.forget(&worktree.folder);
        }
        self.show_note(removed.note(), cx);
    }

    pub(super) fn explain_kept_worktree(
        &mut self,
        not_removed: NotRemovedWorktree,
        cx: &mut Context<Self>,
    ) {
        if self.note_clean_worktree_kept(&not_removed, cx) {
            return;
        }
        let NotRemovedWorktree { wanted, problem } = not_removed;
        let folder = &wanted.worktree.folder;
        self.forget_removal_of(folder);
        self.set_row_of_worktree(folder, row_state_after(&problem));
        if self.has_another_dialog() {
            let name = wanted.worktree.shown_name();
            self.show_note(format!("{name} was not removed"), cx);
            return;
        }
        let target = RemovalTarget {
            main_folder: wanted.main_folder,
            worktree: wanted.worktree,
        };
        match problem {
            RemovalProblem::HasNewChanges(contents) => {
                self.ask_before_removing(ContentsToLose { target, contents }, cx);
            }
            RemovalProblem::Locked => self.explain(KeptWorktree::locked(target), cx),
            RemovalProblem::NoAnswer => self.explain(KeptWorktree::unknown(target), cx),
            RemovalProblem::Refused => self.explain(KeptWorktree::refused(target), cx),
        }
    }

    fn forget_removal_of(&mut self, folder: &Path) {
        let is_another = |target: &RemovalTarget| target.worktree.folder != folder;
        self.worktrees.being_removed.retain(is_another);
    }

    pub(in crate::application) fn make_way_for_question(&mut self, question: &Question) {
        self.forget_worktree_to_make();
        let is_about_a_worktree = matches!(
            question.kind,
            QuestionKind::RemoveWorktree(_)
                | QuestionKind::CheckWorktreeAgain(_)
                | QuestionKind::RemoveCleanWorktrees(_)
        );
        if !is_about_a_worktree {
            self.stop_reading_worktree_list();
            self.worktrees.list = None;
        }
        let shown = self
            .worktrees
            .list
            .as_mut()
            .filter(|list| list.visibility == ListVisibility::Shown);
        if let Some(list) = shown {
            list.visibility = ListVisibility::Suspended;
        }
    }
}

struct ContentsToLose {
    target: RemovalTarget,
    contents: WorktreeContents,
}

pub struct RemovedWorktree {
    pub wanted: WantedRemoval,
    pub branch: BranchEnd,
}

pub struct NotRemovedWorktree {
    pub wanted: WantedRemoval,
    pub problem: RemovalProblem,
}

impl RemovedWorktree {
    fn note(&self) -> String {
        let name = self.wanted.worktree.shown_name();
        match self.branch {
            BranchEnd::Kept => format!("{name} removed"),
            BranchEnd::Deleted => format!("{name} and its branch removed"),
            BranchEnd::KeptByGit => {
                format!("{name} removed. git kept the branch, because its work isn't merged.")
            }
        }
    }
}

fn row_state_after(problem: &RemovalProblem) -> RowState {
    let state = match problem {
        RemovalProblem::HasNewChanges(contents) => WorktreeState::Checked(contents.clone()),
        RemovalProblem::Locked => WorktreeState::Locked,
        RemovalProblem::NoAnswer | RemovalProblem::Refused => WorktreeState::Unknown,
    };
    RowState::Known(state)
}
