use omegaterm_engine::folders::PersonalFolders;
use semver::Version;

use crate::window::update_stage::UpdateStage;

use super::installation::Installation;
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
        match self.try_to_install(&SavedUpdate::in_folders(folders)) {
            Ok(step) => step,
            Err(problem) => {
                log::error!("The saved update was not installed: {problem}");
                StartStep::OpenWindow(UpdateStage::Failed)
            }
        }
    }

    fn try_to_install(&self, saved: &SavedUpdate) -> Result<StartStep, UpdateError> {
        let newer = saved.take()?.filter(|update| update.version > self.version);
        let Some(update) = newer else {
            return Ok(StartStep::default());
        };
        self.install(update)?;
        Ok(StartStep::OpenNewVersion(self.installation.clone()))
    }

    fn install(&self, update: DownloadedUpdate) -> Result<(), UpdateError> {
        self.publisher.check(&update.version, &update.signed)?;
        self.installation.install(update, &self.publisher)
    }
}
