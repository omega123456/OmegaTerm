use omegaterm_engine::folders::PersonalFolders;
use semver::Version;

use crate::window::update_stage::UpdateStage;

#[cfg(windows)]
use super::helper::HelperCall;
use super::installation::Installation;
#[cfg(windows)]
use super::installer_guard::HelperTask;
use super::installer_guard::{InstallerGuard, LastAttempt};
use super::publisher::{UpdateError, UpdatePublisher};
use super::saved_update::{DownloadedUpdate, SavedUpdate};

pub const RUNNING_VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn running_version() -> Result<Version, semver::Error> {
    Version::parse(RUNNING_VERSION)
}

#[derive(Clone, Debug)]
pub struct InstalledCopy {
    pub installation: Installation,
    pub publisher: UpdatePublisher,
    pub version: Version,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StartStep {
    OpenWindow(UpdateStage),
    OpenNewVersion(Installation),
    LeaveToHelper,
}

impl Default for StartStep {
    fn default() -> Self {
        Self::OpenWindow(UpdateStage::Nothing)
    }
}

impl InstalledCopy {
    pub fn of_current_program() -> anyhow::Result<Option<Self>> {
        let Some(installation) = Installation::of_current_program() else {
            return Ok(None);
        };
        Ok(Some(Self {
            installation,
            publisher: UpdatePublisher::project()?,
            version: running_version()?,
        }))
    }

    pub fn install_saved_update(&self, folders: &PersonalFolders) -> StartStep {
        match self.try_to_install(folders) {
            Ok(step) => step,
            Err(problem) => {
                log::error!("The saved update was not installed: {problem}");
                StartStep::OpenWindow(UpdateStage::Failed)
            }
        }
    }

    fn try_to_install(&self, folders: &PersonalFolders) -> Result<StartStep, UpdateError> {
        let guard = InstallerGuard::in_folders(folders);
        match self.last_attempt(&guard) {
            LastAttempt::CutOff => return self.undo_last_attempt(folders),
            LastAttempt::Failed => {
                clean_up_after(&guard);
                return Ok(StartStep::OpenWindow(UpdateStage::Failed));
            }
            LastAttempt::None | LastAttempt::Installed => clean_up_after(&guard),
        }
        let saved = SavedUpdate::in_folders(folders).take()?;
        let Some(update) = saved.filter(|update| update.version > self.version) else {
            return Ok(StartStep::default());
        };
        self.publisher.check(&update.version, &update.signed)?;
        self.install(update, folders)
    }

    fn last_attempt(&self, guard: &InstallerGuard) -> LastAttempt {
        guard.last_attempt(&self.version).unwrap_or_else(|problem| {
            log::warn!("The last update could not be looked up: {problem}");
            LastAttempt::Failed
        })
    }

    #[cfg(windows)]
    fn undo_last_attempt(&self, folders: &PersonalFolders) -> Result<StartStep, UpdateError> {
        log::error!("The last update was cut off. The previous version is brought back");
        InstallerGuard::in_folders(folders).note_undoing(&self.version)?;
        self.leave_to_helper(HelperTask::BringBackPreviousVersion, folders)
    }

    #[cfg(target_os = "macos")]
    fn undo_last_attempt(&self, folders: &PersonalFolders) -> Result<StartStep, UpdateError> {
        log::warn!("A previous version was kept, which only happens on Windows. It is removed");
        clean_up_after(&InstallerGuard::in_folders(folders));
        Ok(StartStep::default())
    }

    #[cfg(windows)]
    fn leave_to_helper(
        &self,
        task: HelperTask,
        folders: &PersonalFolders,
    ) -> Result<StartStep, UpdateError> {
        let program = self.installation.program().into();
        HelperCall { task, program }.start(folders)?;
        Ok(StartStep::LeaveToHelper)
    }

    #[cfg(target_os = "macos")]
    fn install(
        &self,
        update: DownloadedUpdate,
        _folders: &PersonalFolders,
    ) -> Result<StartStep, UpdateError> {
        self.installation.install(update, &self.publisher)?;
        Ok(StartStep::OpenNewVersion(self.installation.clone()))
    }

    #[cfg(windows)]
    fn install(
        &self,
        update: DownloadedUpdate,
        folders: &PersonalFolders,
    ) -> Result<StartStep, UpdateError> {
        let guard = InstallerGuard::in_folders(folders);
        guard.prepare(&update)?;
        self.leave_to_helper(HelperTask::Install, folders)
            .inspect_err(|_| clean_up_after(&guard))
    }
}

fn clean_up_after(guard: &InstallerGuard) {
    if let Err(problem) = guard.clean_up() {
        log::warn!("The files of the last update were not removed: {problem}");
    }
}
