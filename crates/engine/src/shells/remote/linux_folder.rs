use std::path::{Path, PathBuf};

use crate::contract::shells::ShellId;
use crate::shells::posix_paths::has_drive_letter;

const NETWORK_PATH_START: &str = "//";

#[derive(Clone, Copy, Debug)]
pub struct WantedFolder<'session> {
    pub shell: &'session ShellId,
    pub folder: &'session Path,
    pub otherwise: &'session Path,
}

impl WantedFolder<'_> {
    pub fn start_folder(&self) -> PathBuf {
        let is_linux_shell = matches!(self.shell, ShellId::Wsl(_));
        if let Some(folder) = linux_folder(self.folder).filter(|_| is_linux_shell) {
            return folder;
        }
        if self.folder.is_dir() {
            return self.folder.into();
        }
        self.otherwise.into()
    }
}

pub fn linux_folder(folder: &Path) -> Option<PathBuf> {
    let slashed = folder.to_string_lossy().replace('\\', "/");
    let is_windows_folder = has_drive_letter(&slashed) || slashed.starts_with(NETWORK_PATH_START);
    let is_linux_folder = !slashed.is_empty() && !is_windows_folder;
    is_linux_folder.then(|| slashed.into())
}
