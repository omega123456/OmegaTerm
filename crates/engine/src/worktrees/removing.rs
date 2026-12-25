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
    BranchEnd, RemovalProblem, WantedRemoval, WorktreeFolder, WorktreeState,
};
use crate::git::{GitProblem, GitWork};

const PATIENCE: Duration = Duration::from_secs(5 * 60);
const ALLOW_LONG_PATHS: [&str; 2] = ["-c", "core.longpaths=true"];

pub struct Removal<'removal> {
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
        match question.answer().state {
            WorktreeState::Unknown => Err(RemovalProblem::NoAnswer),
            WorktreeState::Locked => Err(RemovalProblem::Locked),
            WorktreeState::FolderMissing => Ok(()),
            WorktreeState::Checked(contents) => {
                let is_agreed = self.wanted.is_forced || !contents.needs_force();
                is_agreed
                    .then_some(())
                    .ok_or(RemovalProblem::HasNewChanges(contents))
            }
        }
    }

    fn remove_worktree(&self) -> Result<(), RemovalProblem> {
        let result = self.removing_work();
        if result.is_ok() {
            return Ok(());
        }
        if result == Err(GitProblem::Refused) && self.has_git_forgotten_it() {
            return fs::remove_dir_all(&self.wanted.worktree.folder)
                .map_err(|_| RemovalProblem::Refused);
        }
        Err(RemovalProblem::Refused)
    }

    fn removing_work(&self) -> Result<(), GitProblem> {
        let command = ALLOW_LONG_PATHS.iter().chain(&["worktree", "remove"]);
        let force = self.wanted.is_forced.then_some("--force");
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
