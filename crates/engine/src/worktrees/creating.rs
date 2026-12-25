use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crossbeam_channel::{Receiver, never};

use super::exclusion::FolderInsideRepository;
use super::folder::real_folder;
use super::listing::worktrees_of;
use super::name_check::{NameCheck, NewFolder};
use super::overview::OverviewQuestion;
use crate::contract::worktrees::{
    CreatedWorktree, WantedWorktree, WorktreeEntry, WorktreeFolder, WorktreeOverview,
    WorktreeProblem,
};
use crate::git::{GitProblem, GitWork};

const PATIENCE_FOR_SMALL_WORK: Duration = Duration::from_secs(30);
const BRANCH_START: &str = "refs/heads/";

pub struct Creation<'creation> {
    pub wanted: &'creation WantedWorktree,
    pub setting: &'creation WorktreeFolder,
    pub home: &'creation Path,
    pub search_path: Option<&'creation OsStr>,
    pub stop: &'creation Receiver<()>,
}

struct UnfinishedWorktree<'creation> {
    repository: &'creation Path,
    branch: &'creation str,
    folder: PathBuf,
    made_branch_at: Option<String>,
}

impl Creation<'_> {
    pub fn run(&self) -> Result<CreatedWorktree, WorktreeProblem> {
        let question = OverviewQuestion {
            place: &self.wanted.place,
            setting: self.setting,
            home: self.home,
        };
        let overview = question.answer()?;
        let unfinished = self.prepare(&overview)?;
        let result = self.fill(&unfinished);
        let ready = self.ready_worktree(&unfinished, result);
        if ready.is_err() {
            unfinished.clear_away();
        }
        ready
    }

    fn prepare(
        &self,
        overview: &WorktreeOverview,
    ) -> Result<UnfinishedWorktree<'_>, WorktreeProblem> {
        let branch = self.wanted.name.trim();
        match NameCheck::of(branch, overview) {
            NameCheck::NewBranch(place) => {
                let commit = overview.start.commit.clone();
                self.prepared(place, Some(commit))
            }
            NameCheck::ExistingBranch(place) => self.prepared(place, None),
            _ => Err(WorktreeProblem::NameNotFree),
        }
    }

    fn prepared(
        &self,
        place: NewFolder,
        new_branch_at: Option<String>,
    ) -> Result<UnfinishedWorktree<'_>, WorktreeProblem> {
        let repository = &self.wanted.place.folder;
        let branch = self.wanted.name.trim();
        self.make_empty_folder(&place.folder)?;
        let unfinished = UnfinishedWorktree {
            repository,
            branch,
            folder: place.folder,
            made_branch_at: None,
        };
        let Some(commit) = new_branch_at else {
            return Ok(unfinished);
        };
        let made = small_work(repository, &["branch", "--no-track", branch, &commit]);
        if let Err(problem) = made {
            unfinished.clear_away();
            return Err(problem.into());
        }
        Ok(UnfinishedWorktree {
            made_branch_at: Some(commit),
            ..unfinished
        })
    }

    fn make_empty_folder(&self, folder: &Path) -> Result<(), WorktreeProblem> {
        let around = folder.parent().unwrap_or(folder);
        FolderInsideRepository {
            main_folder: &self.wanted.place.main_folder,
            folder: around,
        }
        .keep_out_of_git_status();
        fs::create_dir_all(around)
            .and_then(|()| fs::create_dir(folder))
            .map_err(|error| match error.kind() {
                io::ErrorKind::AlreadyExists => WorktreeProblem::NameNotFree,
                _ => WorktreeProblem::FolderNotMade,
            })
    }

    fn fill(&self, unfinished: &UnfinishedWorktree<'_>) -> Result<(), GitProblem> {
        let work = GitWork {
            folder: unfinished.repository,
            arguments: vec![
                "worktree".into(),
                "add".into(),
                unfinished.folder.clone().into(),
                unfinished.branch.into(),
            ],
            search_path: self.search_path,
            patience: None,
            stop: self.stop,
        };
        work.run()
    }

    fn ready_worktree(
        &self,
        unfinished: &UnfinishedWorktree<'_>,
        result: Result<(), GitProblem>,
    ) -> Result<CreatedWorktree, WorktreeProblem> {
        let Err(problem) = result else {
            return Ok(unfinished.finished(false));
        };
        let may_be_a_failed_hook = problem == GitProblem::Refused;
        if may_be_a_failed_hook && unfinished.is_complete() {
            return Ok(unfinished.finished(true));
        }
        Err(problem.into())
    }
}

impl UnfinishedWorktree<'_> {
    fn finished(&self, has_hook_failed: bool) -> CreatedWorktree {
        CreatedWorktree {
            folder: real_folder(&self.folder),
            has_hook_failed,
        }
    }

    fn is_complete(&self) -> bool {
        let folder = real_folder(&self.folder);
        let is_ready =
            |worktree: &WorktreeEntry| worktree.folder == folder && worktree.lock.is_none();
        worktrees_of(self.repository).is_ok_and(|worktrees| worktrees.iter().any(is_ready))
    }

    fn clear_away(&self) {
        let remove: [OsString; 5] = [
            "worktree".into(),
            "remove".into(),
            "--force".into(),
            "--force".into(),
            self.folder.clone().into(),
        ];
        let _ = fs::remove_dir_all(&self.folder);
        let _ = finish_small_work(self.repository, remove.into());
        if let Some(commit) = &self.made_branch_at {
            let branch = format!("{BRANCH_START}{}", self.branch);
            let _ = small_work(self.repository, &["update-ref", "-d", &branch, commit]);
        }
    }
}

fn small_work(folder: &Path, arguments: &[&str]) -> Result<(), GitProblem> {
    finish_small_work(folder, arguments.iter().map(Into::into).collect())
}

fn finish_small_work(folder: &Path, arguments: Vec<OsString>) -> Result<(), GitProblem> {
    let work = GitWork {
        folder,
        arguments,
        search_path: None,
        patience: Some(PATIENCE_FOR_SMALL_WORK),
        stop: &never(),
    };
    work.run()
}
