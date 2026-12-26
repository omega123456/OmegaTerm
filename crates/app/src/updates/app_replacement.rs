use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use semver::Version;
use tempfile::TempDir;

use super::privileged_exchange::PrivilegedExchange;

const NEW_APP: &str = "new.app";
const OLD_APP: &str = "old.app";

pub struct AppReplacement {
    installed_app: PathBuf,
    new_version: Version,
    working_folder: TempDir,
}

impl AppReplacement {
    pub fn of(installed_app: &Path, new_version: &Version) -> io::Result<Self> {
        Ok(Self {
            installed_app: installed_app.into(),
            new_version: new_version.clone(),
            working_folder: TempDir::new()?,
        })
    }

    pub fn new_app(&self) -> PathBuf {
        self.working_folder.path().join(NEW_APP)
    }

    fn old_app(&self) -> PathBuf {
        self.working_folder.path().join(OLD_APP)
    }

    pub fn finish(self) -> io::Result<()> {
        let outcome = self.exchange_apps();
        if self.is_old_app_left_behind() {
            let kept_folder = self.working_folder.keep();
            log::error!("The old version is in {}", kept_folder.display());
        }
        outcome
    }

    fn is_old_app_left_behind(&self) -> bool {
        !self.installed_app.exists() && self.old_app().exists()
    }

    fn exchange_apps(&self) -> io::Result<()> {
        match fs::rename(&self.installed_app, self.old_app()) {
            Ok(()) => self.move_new_app_in(),
            Err(problem) if problem.kind() == ErrorKind::PermissionDenied => {
                self.exchange_apps_with_more_rights()
            }
            Err(problem) => Err(problem),
        }
    }

    fn move_new_app_in(&self) -> io::Result<()> {
        fs::rename(self.new_app(), &self.installed_app).or_else(|problem| {
            fs::rename(self.old_app(), &self.installed_app)?;
            Err(problem)
        })
    }

    fn exchange_apps_with_more_rights(&self) -> io::Result<()> {
        let new_app = self.new_app();
        PrivilegedExchange::with_release(&self.installed_app, &new_app, &self.new_version)
            .ask_and_carry_out()
    }
}
