use std::fs;
use std::path::{Path, PathBuf};

use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::worktrees::{
    RepositoryPlace, WantedWorktree, WorktreeContents, WorktreeEntry, WorktreeFolder,
    WorktreeOverview, WorktreeProblem, WorktreeState,
};
use omegaterm_engine::project::ProjectFacts;
use omegaterm_engine::worktrees::checking::WorktreeQuestion;
use omegaterm_engine::worktrees::folder::real_folder;
use omegaterm_engine::worktrees::listing::worktrees_of;
use omegaterm_engine::worktrees::overview::OverviewQuestion;
use tempfile::TempDir;

use crate::real_repository::{create_repository, git};

pub const PROJECT: &str = "shop";

pub struct SampleRepository {
    _files: TempDir,
    pub home: PathBuf,
    pub folder: PathBuf,
    pub setting: WorktreeFolder,
}

impl SampleRepository {
    pub fn new() -> Self {
        let files = TempDir::new().unwrap();
        let home = real_folder(files.path());
        let folder = home.join("code").join(PROJECT);
        create_repository(&folder);
        Self {
            _files: files,
            home,
            folder,
            setting: WorktreeFolder::default(),
        }
    }

    pub fn with_worktrees_in(text: &str) -> Self {
        Self {
            setting: WorktreeFolder::try_from(text.to_owned()).unwrap(),
            ..Self::new()
        }
    }

    pub fn git(&self, arguments: &[&str]) {
        git(&self.folder, arguments);
    }

    pub fn worktree_folder(&self, name: &str) -> PathBuf {
        self.home.join("worktrees").join(PROJECT).join(name)
    }

    pub fn place_of(&self, folder: &Path) -> RepositoryPlace {
        ProjectFacts::read(folder, &self.home).place.unwrap()
    }

    pub fn overview_from(&self, folder: &Path) -> Result<WorktreeOverview, WorktreeProblem> {
        let question = OverviewQuestion {
            place: &self.place_of(folder),
            setting: &self.setting,
            home: &self.home,
        };
        question.answer()
    }

    pub fn overview(&self) -> WorktreeOverview {
        self.overview_from(&self.folder).unwrap()
    }

    pub fn wanted(&self, name: &str) -> WantedWorktree {
        WantedWorktree {
            pane: PaneId::unique(),
            place: self.place_of(&self.folder),
            name: name.into(),
        }
    }

    pub fn add_worktree(&self, name: &str) -> WorktreeEntry {
        let folder = self.worktree_folder(name);
        self.git(&["worktree", "add", "--quiet", &folder.to_string_lossy()]);
        self.listed(&folder).unwrap()
    }

    pub fn listed(&self, folder: &Path) -> Option<WorktreeEntry> {
        let mut worktrees = worktrees_of(&self.folder).unwrap().into_iter();
        worktrees.find(|worktree| worktree.folder == folder)
    }

    pub fn state_of(&self, worktree: &WorktreeEntry) -> WorktreeState {
        let question = WorktreeQuestion {
            main_folder: &self.folder,
            worktree,
        };
        question.answer().state
    }

    pub fn contents_of(&self, worktree: &WorktreeEntry) -> WorktreeContents {
        match self.state_of(worktree) {
            WorktreeState::Checked(contents) => contents,
            other => panic!("{other:?}"),
        }
    }

    pub fn has_branch(&self, name: &str) -> bool {
        let branches = self.overview().local_branches;
        branches.iter().any(|branch| branch == name)
    }

    #[cfg(unix)]
    pub fn write_hook(&self, script: &str) {
        use std::os::unix::fs::PermissionsExt as _;

        let hooks = self.folder.join(".git/hooks");
        fs::create_dir_all(&hooks).unwrap();
        let hook = hooks.join("post-checkout");
        fs::write(&hook, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(hook, fs::Permissions::from_mode(0o700)).unwrap();
        self.git(&["config", "core.hooksPath", &hooks.to_string_lossy()]);
    }

    pub fn write_file(&self, name: &str, text: &str) {
        fs::write(self.folder.join(name), text).unwrap();
    }
}
