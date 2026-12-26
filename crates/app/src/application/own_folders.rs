use std::path::Path;

use omegaterm_engine::folders::{AppCopy, BundledFolders, PersonalFolders};
use omegaterm_engine::logging;

use crate::updates::installation::Installation;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AppIdentity {
    pub identifier: &'static str,
    pub name: &'static str,
}

pub const INSTALLED_APP: AppIdentity = AppIdentity {
    identifier: "com.omegaterm.app",
    name: "omegaTerm",
};
const DEVELOPMENT_APP: AppIdentity = AppIdentity {
    identifier: "com.omegaterm.app.development",
    name: "omegaTerm (development)",
};

impl AppIdentity {
    pub fn of_program(program: &Path) -> Self {
        match AppCopy::of_program(program) {
            AppCopy::Installed => INSTALLED_APP,
            AppCopy::Development => DEVELOPMENT_APP,
        }
    }
}

pub fn prepare(program: &Path, home: &Path) -> anyhow::Result<PersonalFolders> {
    let folders = PersonalFolders::for_program(program, home);
    folders.create()?;
    logging::leave_note_on_crash(&folders);
    Ok(folders)
}

pub fn has_its_files(program: &Path) -> bool {
    let is_installed = Installation::of_program(program).is_some();
    is_installed || BundledFolders::for_program(program).is_some()
}
