use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::contract::shells::{CommandLineKind, PaneLaunch, Platform, ShellId};
use crate::contract::worktrees::{
    RefusalReason, RefusedRepository, RepositoryPlace, shown_worktree_name,
};
use crate::git_branch::{CheckedOut, RepositoryAround, WorkingCopy};
use crate::git_changes::FoundChanges;
use crate::terminal::messages::Message;
use crate::worktrees::folder::real_folder;

pub const HOME_MARK: &str = "~";

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ReportedWorkingCopy {
    pub repository: Option<PathBuf>,
    pub branch: Option<String>,
}

impl ReportedWorkingCopy {
    pub fn read(message: &Message) -> Self {
        let mut values = message.values().into_iter();
        let mut next_value = || values.next().filter(|value| !value.is_empty());
        Self {
            repository: next_value().map(Into::into),
            branch: next_value(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct PlaceElsewhere<'level> {
    pub folder: &'level Path,
    pub home: &'level Path,
    pub working_copy: ReportedWorkingCopy,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ProjectFacts {
    pub project: Option<String>,
    pub branch: Option<String>,
    pub place: Option<RepositoryPlace>,
    pub refusal: Option<RefusedRepository>,
    repository: Option<PathBuf>,
}

impl ProjectFacts {
    pub fn read(folder: &Path, home: &Path) -> Self {
        Self::read_on(folder, home, Platform::current())
    }

    pub fn read_on(folder: &Path, home: &Path, platform: Platform) -> Self {
        match RepositoryAround::of(folder, platform) {
            RepositoryAround::Nowhere => Self::without_reading(folder, home),
            RepositoryAround::Found(copy) => Self::of_working_copy(copy, home),
            RepositoryAround::Refused(refused_folder) => Self {
                refusal: Some(RefusedRepository {
                    folder: refused_folder,
                    reason: RefusalReason::LeadsToAnotherComputer,
                }),
                ..Self::without_reading(folder, home)
            },
        }
    }

    fn of_working_copy(copy: WorkingCopy, home: &Path) -> Self {
        let place = place_of(&copy, home);
        Self {
            project: place.as_ref().map(|place| place.project.clone()),
            branch: copy
                .checked_out
                .as_ref()
                .map(|checked_out| checked_out.text().into()),
            place,
            refusal: None,
            repository: Some(copy.folder),
        }
    }

    pub const fn repository(&self) -> Option<&PathBuf> {
        self.repository.as_ref()
    }

    pub fn note_found_changes(&mut self, repository: &Path, found: FoundChanges) {
        if self.repository.as_deref() != Some(repository) {
            return;
        }
        let is_refused = found == FoundChanges::Refused;
        self.refusal = is_refused.then(|| RefusedRepository {
            folder: repository.into(),
            reason: RefusalReason::NamesAProgram,
        });
    }

    pub fn keeping_the_refusal_of(mut self, before: &Self) -> Self {
        let was_refused_for_a_program = before
            .refusal
            .as_ref()
            .is_some_and(|refusal| refusal.reason == RefusalReason::NamesAProgram);
        let is_same_repository = self.repository == before.repository;
        if was_refused_for_a_program && is_same_repository {
            self.refusal.clone_from(&before.refusal);
        }
        self
    }

    pub fn expected_in(&self, folder: &Path, home: &Path) -> Self {
        let is_same_repository = self
            .repository
            .as_ref()
            .is_some_and(|repository| folder.starts_with(repository));
        if is_same_repository {
            return self.clone();
        }
        Self::without_reading(folder, home)
    }

    pub fn without_reading(folder: &Path, home: &Path) -> Self {
        Self {
            project: project_name(folder, home),
            ..Self::default()
        }
    }

    pub fn elsewhere(place: &PlaceElsewhere<'_>) -> Self {
        let working_copy = &place.working_copy;
        let project = working_copy.repository.as_deref().unwrap_or(place.folder);
        Self {
            project: project_name(project, place.home),
            branch: working_copy.branch.clone(),
            place: None,
            refusal: None,
            repository: working_copy.repository.clone(),
        }
    }

    pub fn expected_at_start(launch: &PaneLaunch, home: &Path) -> Self {
        if !knows_its_folder_at_start(&launch.shell) {
            return Self::default();
        }
        Self::without_reading(&launch.folder, home)
    }
}

pub const fn knows_its_folder_at_start(shell: &ShellId) -> bool {
    let is_in_linux = matches!(shell, ShellId::Wsl(_));
    let is_plain = matches!(shell.command_line(), CommandLineKind::Plain);
    !is_in_linux && !is_plain
}

fn place_of(copy: &WorkingCopy, home: &Path) -> Option<RepositoryPlace> {
    let main_folder = copy.main_folder();
    let branch = copy.checked_out.as_ref().and_then(CheckedOut::branch);
    let is_worktree = copy.main_repository.is_some();
    Some(RepositoryPlace {
        project: project_name(&main_folder, home)?,
        main_folder: real_folder(&main_folder),
        folder: real_folder(&copy.folder),
        worktree: is_worktree.then(|| readable(shown_worktree_name(branch, &copy.folder).as_ref())),
    })
}

fn project_name(folder: &Path, home: &Path) -> Option<String> {
    if folder == home {
        return Some(HOME_MARK.into());
    }
    let name = folder.file_name().unwrap_or(folder.as_os_str());
    Some(readable(name)).filter(|name| !name.is_empty())
}

pub fn readable(name: &OsStr) -> String {
    name.to_string_lossy()
        .chars()
        .filter(|character| !character.is_control())
        .collect()
}
