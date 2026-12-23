use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::Command;

use omegaterm_engine::folders::PersonalFolders;
use semver::Version;
use serde::{Deserialize, Serialize};

use super::patience::keep_trying;
use super::saved_update::{DownloadedUpdate, remove_if_present, write_whole};

const ATTEMPT_FILE: &str = "attempt.json";
const INSTALLER_FILE: &str = "setup.exe";
const HELPER_FILE: &str = "update-helper.exe";
const PREVIOUS_VERSION_FOLDER: &str = "previous-version";
const UNFINISHED_COPY_FOLDER: &str = "previous-version.unfinished";
const INSTALLER_ARGUMENTS: [&str; 2] = [SHOW_ONLY_PROGRESS, WITHOUT_NEW_SHORTCUTS];
const SHOW_ONLY_PROGRESS: &str = "/P";
const WITHOUT_NEW_SHORTCUTS: &str = "/NS";

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Attempt {
    pub version: Version,
    pub is_being_undone: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LastAttempt {
    None,
    Installed,
    Failed,
    CutOff,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HelperTask {
    Install,
    BringBackPreviousVersion,
}

#[derive(Clone, Debug)]
pub struct InstallerGuard {
    folder: PathBuf,
}

impl InstallerGuard {
    pub fn in_folders(folders: &PersonalFolders) -> Self {
        Self {
            folder: folders.downloaded_update(),
        }
    }

    pub fn prepare(&self, update: &DownloadedUpdate) -> io::Result<()> {
        write_whole(&self.installer(), &update.signed.contents)?;
        self.remember(&Attempt {
            version: update.version.clone(),
            is_being_undone: false,
        })
    }

    pub fn copy_helper(&self, program: &Path) -> io::Result<PathBuf> {
        let helper = self.folder.join(HELPER_FILE);
        fs::copy(program, &helper)?;
        Ok(helper)
    }

    pub fn last_attempt(&self, running_version: &Version) -> io::Result<LastAttempt> {
        let attempt = self.read_attempt()?;
        let was_undone_before = attempt
            .as_ref()
            .is_some_and(|attempt| attempt.is_being_undone);
        if self.previous_version().is_dir() && !was_undone_before {
            return Ok(LastAttempt::CutOff);
        }
        Ok(match attempt {
            None => LastAttempt::None,
            Some(attempt) if attempt.version <= *running_version => LastAttempt::Installed,
            Some(_) => LastAttempt::Failed,
        })
    }

    pub fn note_undoing(&self, running_version: &Version) -> io::Result<()> {
        let version = self
            .read_attempt()?
            .map_or_else(|| running_version.clone(), |attempt| attempt.version);
        self.remember(&Attempt {
            version,
            is_being_undone: true,
        })
    }

    pub fn clean_up(&self) -> io::Result<()> {
        remove_if_present(&self.attempt_file())?;
        remove_if_present(&self.installer())?;
        remove_folder_if_present(&self.previous_version())?;
        remove_folder_if_present(&self.unfinished_copy())?;
        remove_if_present(&self.folder.join(HELPER_FILE))
    }

    fn remember(&self, attempt: &Attempt) -> io::Result<()> {
        write_whole(&self.attempt_file(), &serde_json::to_vec(attempt)?)
    }

    fn read_attempt(&self) -> io::Result<Option<Attempt>> {
        match fs::read(self.attempt_file()) {
            Ok(text) => Ok(serde_json::from_slice(&text)?),
            Err(problem) if problem.kind() == ErrorKind::NotFound => Ok(None),
            Err(problem) => Err(problem),
        }
    }

    fn attempt_file(&self) -> PathBuf {
        self.folder.join(ATTEMPT_FILE)
    }

    pub fn installer(&self) -> PathBuf {
        self.folder.join(INSTALLER_FILE)
    }

    pub fn previous_version(&self) -> PathBuf {
        self.folder.join(PREVIOUS_VERSION_FOLDER)
    }

    fn unfinished_copy(&self) -> PathBuf {
        self.folder.join(UNFINISHED_COPY_FOLDER)
    }
}

#[derive(Clone, Debug)]
pub struct GuardedInstallation {
    pub guard: InstallerGuard,
    pub program: PathBuf,
}

impl GuardedInstallation {
    pub fn carry_out(&self, task: HelperTask) -> io::Result<()> {
        keep_trying(|| self.try_to_change_program())?;
        match task {
            HelperTask::Install => self.install(),
            HelperTask::BringBackPreviousVersion => self.bring_back_previous_version(),
        }
    }

    fn install(&self) -> io::Result<()> {
        self.keep_previous_version()?;
        if self.has_installer_worked() {
            return remove_folder_if_present(&self.guard.previous_version());
        }
        log::error!("The installer did not finish. The previous version is brought back");
        self.bring_back_previous_version()
    }

    fn keep_previous_version(&self) -> io::Result<()> {
        let unfinished = self.guard.unfinished_copy();
        remove_folder_if_present(&unfinished)?;
        remove_folder_if_present(&self.guard.previous_version())?;
        copy_folder(self.app_folder(), &unfinished)?;
        fs::rename(unfinished, self.guard.previous_version())
    }

    fn has_installer_worked(&self) -> bool {
        let status = Command::new(self.guard.installer())
            .args(INSTALLER_ARGUMENTS)
            .status();
        let has_succeeded = match status {
            Ok(status) => status.success(),
            Err(problem) => {
                log::error!("The installer did not start: {problem}");
                false
            }
        };
        has_succeeded && self.program.is_file()
    }

    fn bring_back_previous_version(&self) -> io::Result<()> {
        copy_folder(&self.guard.previous_version(), self.app_folder())?;
        remove_folder_if_present(&self.guard.previous_version())
    }

    fn app_folder(&self) -> &Path {
        self.program.parent().unwrap_or(&self.program)
    }

    fn try_to_change_program(&self) -> io::Result<()> {
        match OpenOptions::new().append(true).open(&self.program) {
            Err(problem) if problem.kind() != ErrorKind::NotFound => Err(problem),
            _ => Ok(()),
        }
    }
}

fn copy_folder(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        copy_entry(&entry.path(), &to.join(entry.file_name()))?;
    }
    Ok(())
}

fn copy_entry(from: &Path, to: &Path) -> io::Result<()> {
    if from.is_dir() {
        return copy_folder(from, to);
    }
    fs::copy(from, to).map(|_| ())
}

fn remove_folder_if_present(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(problem) if problem.kind() != ErrorKind::NotFound => Err(problem),
        _ => Ok(()),
    }
}
