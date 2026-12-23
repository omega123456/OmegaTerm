use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::process::Command;

use omegaterm_engine::folders::PersonalFolders;

use super::installer_guard::{GuardedInstallation, HelperTask, InstallerGuard};

const INSTALL_ARGUMENT: &str = "--install-update";
const BRING_BACK_ARGUMENT: &str = "--bring-back-previous-version";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HelperCall {
    pub task: HelperTask,
    pub program: PathBuf,
}

impl HelperCall {
    pub fn from_arguments(arguments: impl IntoIterator<Item = OsString>) -> Option<Self> {
        let mut arguments = arguments.into_iter();
        let task = match arguments.next()?.to_str()? {
            INSTALL_ARGUMENT => HelperTask::Install,
            BRING_BACK_ARGUMENT => HelperTask::BringBackPreviousVersion,
            _ => return None,
        };
        let program = arguments.next()?.into();
        Some(Self { task, program })
    }

    pub fn into_arguments(self) -> [OsString; 2] {
        let task = match self.task {
            HelperTask::Install => INSTALL_ARGUMENT,
            HelperTask::BringBackPreviousVersion => BRING_BACK_ARGUMENT,
        };
        [task.into(), self.program.into()]
    }

    pub fn carry_out(&self, folders: &PersonalFolders) -> io::Result<()> {
        let installation = GuardedInstallation {
            guard: InstallerGuard::in_folders(folders),
            program: self.program.clone(),
        };
        installation.carry_out(self.task)
    }

    pub fn start(self, folders: &PersonalFolders) -> io::Result<()> {
        let guard = InstallerGuard::in_folders(folders);
        let helper = guard.copy_helper(&self.program)?;
        Command::new(helper)
            .args(self.into_arguments())
            .current_dir(folders.downloaded_update())
            .spawn()
            .map(|_| ())
    }
}
