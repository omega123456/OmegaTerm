use std::path::{Path, PathBuf};

use crate::contract::project_commands::ToolAvailability;

#[derive(Clone, Debug, Default)]
pub struct KnownTools {
    folders: Option<Vec<PathBuf>>,
}

impl KnownTools {
    pub const fn unknown() -> Self {
        Self { folders: None }
    }

    pub const fn from_folders(folders: Vec<PathBuf>) -> Self {
        Self {
            folders: Some(folders),
        }
    }

    pub fn availability(&self, program: &str) -> ToolAvailability {
        let Some(folders) = &self.folders else {
            return ToolAvailability::Unknown;
        };
        let is_found = folders
            .iter()
            .any(|folder| has_executable_in(folder, program));
        match is_found {
            true => ToolAvailability::Available,
            false => ToolAvailability::Missing,
        }
    }
}

#[cfg(unix)]
fn has_executable_in(folder: &Path, program: &str) -> bool {
    use std::os::unix::fs::PermissionsExt as _;

    const EXECUTABLE_BITS: u32 = 0o111;

    let path = folder.join(program);
    let Ok(metadata) = std::fs::metadata(&path) else {
        return false;
    };
    metadata.is_file() && (metadata.permissions().mode() & EXECUTABLE_BITS) != 0
}

#[cfg(windows)]
fn has_executable_in(folder: &Path, program: &str) -> bool {
    const EXTENSIONS: [&str; 4] = ["exe", "cmd", "bat", "com"];

    if folder.join(program).is_file() {
        return true;
    }
    EXTENSIONS
        .iter()
        .any(|extension| folder.join(format!("{program}.{extension}")).is_file())
}
