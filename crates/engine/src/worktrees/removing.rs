use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::time::Duration;

use crossbeam_channel::never;

use super::checking::WorktreeQuestion;
use super::folder::WorktreePlaces;
use super::listing::worktrees_of;
use super::small_work::small_work;
use crate::contract::worktrees::{
    BranchEnd, RemovalProblem, WantedRemoval, WorktreeContents, WorktreeEntry, WorktreeFolder,
    WorktreeState,
};
use crate::git::{GitProblem, GitWork};

const PATIENCE: Duration = Duration::from_secs(5 * 60);
const ALLOW_LONG_PATHS: [&str; 2] = ["-c", "core.longpaths=true"];

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum RemovalRule {
    AsAgreed,
    OnlyIfAllInMain,
}

pub struct Removal<'removal> {
    pub rule: RemovalRule,
    pub wanted: &'removal WantedRemoval,
    pub setting: &'removal WorktreeFolder,
    pub home: &'removal Path,
}

impl Removal<'_> {
    pub fn run(&self) -> Result<BranchEnd, RemovalProblem> {
        self.check_again()?;
        self.remove_worktree()?;
        self.remove_empty_project_folder();
        Ok(self.end_of_branch())
    }

    fn check_again(&self) -> Result<(), RemovalProblem> {
        let question = WorktreeQuestion {
            main_folder: &self.wanted.main_folder,
            worktree: &self.wanted.worktree,
        };
        let checked = question.answer();
        match checked.state {
            WorktreeState::Locked => Err(RemovalProblem::Locked),
            WorktreeState::FolderMissing if self.rule == RemovalRule::AsAgreed => Ok(()),
            WorktreeState::Unknown | WorktreeState::FolderMissing => Err(RemovalProblem::NoAnswer),
            WorktreeState::Checked(contents) => self.agrees_with(&checked.worktree, contents),
        }
    }

    fn agrees_with(
        &self,
        worktree: &WorktreeEntry,
        contents: WorktreeContents,
    ) -> Result<(), RemovalProblem> {
        let can_remove = match self.rule {
            RemovalRule::AsAgreed => self.is_forced() || !contents.needs_force(),
            RemovalRule::OnlyIfAllInMain => contents.is_all_in_main(),
        };
        if !can_remove {
            return Err(RemovalProblem::HasNewChanges(contents));
        }
        let must_name_the_same_branch =
            self.rule == RemovalRule::OnlyIfAllInMain && self.wanted.deletes_branch;
        let names_another_branch = worktree.branch != self.wanted.worktree.branch;
        if must_name_the_same_branch && names_another_branch {
            return Err(RemovalProblem::NoAnswer);
        }
        Ok(())
    }

    fn is_forced(&self) -> bool {
        self.rule == RemovalRule::AsAgreed && self.wanted.is_forced
    }

    fn remove_worktree(&self) -> Result<(), RemovalProblem> {
        let result = self.removing_work();
        if result.is_ok() {
            return Ok(());
        }
        let may_remove_forgotten_folder =
            self.rule == RemovalRule::AsAgreed && result == Err(GitProblem::Refused);
        if may_remove_forgotten_folder && self.has_git_forgotten_it() {
            return fs::remove_dir_all(&self.wanted.worktree.folder)
                .map_err(|_| RemovalProblem::Refused);
        }
        Err(RemovalProblem::Refused)
    }

    fn removing_work(&self) -> Result<(), GitProblem> {
        let command = ALLOW_LONG_PATHS.iter().chain(&["worktree", "remove"]);
        let force = self.is_forced().then_some("--force");
        let folder = OsString::from(&self.wanted.worktree.folder);
        let work = GitWork {
            folder: &self.wanted.main_folder,
            arguments: command
                .copied()
                .chain(force)
                .map(OsString::from)
                .chain([folder])
                .collect(),
            search_path: None,
            patience: Some(PATIENCE),
            stop: &never(),
        };
        work.run()
    }

    fn has_git_forgotten_it(&self) -> bool {
        let folder = &self.wanted.worktree.folder;
        worktrees_of(&self.wanted.main_folder)
            .is_ok_and(|worktrees| worktrees.iter().all(|worktree| worktree.folder != *folder))
    }

    fn remove_empty_project_folder(&self) {
        let is_made_for_one_project = self.setting.as_str().contains(WorktreeFolder::PROJECT);
        let folder = WorktreePlaces {
            setting: self.setting,
            main_folder: &self.wanted.main_folder,
            home: self.home,
        }
        .folder();
        if is_made_for_one_project {
            let _ = fs::remove_dir(folder);
        }
    }

    fn end_of_branch(&self) -> BranchEnd {
        let branch = self.wanted.worktree.branch.as_deref();
        let Some(branch) = branch.filter(|_| self.wanted.deletes_branch) else {
            return BranchEnd::Kept;
        };
        let deleted = small_work(
            &self.wanted.main_folder,
            &["branch", "-d", "--quiet", "--", branch],
        );
        match deleted {
            Ok(()) => BranchEnd::Deleted,
            Err(_) => BranchEnd::KeptByGit,
        }
    }
}
