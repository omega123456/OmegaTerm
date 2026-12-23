use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

use omegaterm_engine::agents::rule_updates::SignedFile;
use omegaterm_engine::folders::PersonalFolders;
use semver::Version;
use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

const PACKAGE_FILE: &str = "package";
const DESCRIPTION_FILE: &str = "update.json";

#[derive(Clone, Debug)]
pub struct DownloadedUpdate {
    pub version: Version,
    pub signed: SignedFile,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct UpdateDescription {
    pub version: Version,
    pub signature: String,
}

#[derive(Clone, Debug)]
pub struct SavedUpdate {
    folder: PathBuf,
}

impl SavedUpdate {
    pub fn in_folders(folders: &PersonalFolders) -> Self {
        Self {
            folder: folders.downloaded_update(),
        }
    }

    pub fn write_package(&self, package: &[u8]) -> io::Result<()> {
        write_whole(&self.package_file(), package)
    }

    pub fn finish(&self, description: &UpdateDescription) -> io::Result<()> {
        let text = serde_json::to_vec(description)?;
        write_whole(&self.description_file(), &text)
    }

    pub fn take(&self) -> io::Result<Option<DownloadedUpdate>> {
        let update = self.read();
        remove_if_present(&self.description_file())?;
        remove_if_present(&self.package_file())?;
        update
    }

    fn read(&self) -> io::Result<Option<DownloadedUpdate>> {
        let description_file = self.description_file();
        if !description_file.exists() {
            return Ok(None);
        }
        let description: UpdateDescription = serde_json::from_slice(&fs::read(description_file)?)?;
        Ok(Some(DownloadedUpdate {
            version: description.version,
            signed: SignedFile {
                contents: fs::read(self.package_file())?,
                signature: description.signature,
            },
        }))
    }

    pub fn package_file(&self) -> PathBuf {
        self.folder.join(PACKAGE_FILE)
    }

    pub fn description_file(&self) -> PathBuf {
        self.folder.join(DESCRIPTION_FILE)
    }
}

pub(super) fn write_whole(path: &Path, contents: &[u8]) -> io::Result<()> {
    let folder = path.parent().unwrap_or(path);
    let mut unfinished_file = NamedTempFile::new_in(folder)?;
    unfinished_file.write_all(contents)?;
    unfinished_file.persist(path)?;
    Ok(())
}

pub(super) fn remove_if_present(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(problem) if problem.kind() != ErrorKind::NotFound => Err(problem),
        _ => Ok(()),
    }
}
