use std::env;
#[cfg(target_os = "macos")]
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use cargo_packager_updater::{Config, Update, UpdateFormat, WindowsConfig};

#[cfg(target_os = "macos")]
use super::app_replacement::AppReplacement;
use super::publisher::{UpdateError, UpdatePublisher};
use super::saved_update::DownloadedUpdate;

const WITHOUT_NEW_SHORTCUTS: &str = "/NS";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Installation {
    place: PathBuf,
}

impl Installation {
    pub fn of_current_program() -> Option<Self> {
        Self::of_program(&env::current_exe().ok()?)
    }

    pub fn of_program(program: &Path) -> Option<Self> {
        installed_place(program).map(|place| Self { place })
    }

    pub fn place(&self) -> &Path {
        &self.place
    }

    pub fn install(
        &self,
        update: DownloadedUpdate,
        publisher: &UpdatePublisher,
    ) -> Result<(), UpdateError> {
        let installing = Update {
            config: installer_configuration(),
            body: None,
            current_version: String::new(),
            version: update.version.to_string(),
            date: None,
            target: String::new(),
            extract_path: self.place.clone(),
            download_url: publisher.feed.clone(),
            signature: update.signed.signature,
            timeout: None,
            headers: Default::default(),
            format: format_for_this_system(),
        };
        put_in_place(installing, update.signed.contents)
    }

    pub fn open_again(&self) -> io::Result<()> {
        open_place(&self.place)
    }
}

fn installer_configuration() -> Config {
    Config {
        windows: Some(WindowsConfig {
            installer_args: Some(vec![WITHOUT_NEW_SHORTCUTS.into()]),
            install_mode: None,
        }),
        ..Config::default()
    }
}

#[cfg(target_os = "macos")]
fn installed_place(program: &Path) -> Option<PathBuf> {
    const PROGRAM_FOLDER: &str = "Contents/MacOS";
    const BUNDLE_EXTENSION: &str = "app";

    let program_folder = program.parent()?;
    if !program_folder.ends_with(PROGRAM_FOLDER) {
        return None;
    }
    program_folder
        .ancestors()
        .find(|folder| {
            folder
                .extension()
                .is_some_and(|extension| extension == BUNDLE_EXTENSION)
        })
        .map(Path::to_path_buf)
}

#[cfg(windows)]
fn installed_place(program: &Path) -> Option<PathBuf> {
    const UNINSTALLER: &str = "uninstall.exe";

    program
        .parent()
        .filter(|folder| folder.join(UNINSTALLER).is_file())
        .map(Path::to_path_buf)
}

#[cfg(target_os = "macos")]
const fn format_for_this_system() -> UpdateFormat {
    UpdateFormat::App
}

#[cfg(windows)]
const fn format_for_this_system() -> UpdateFormat {
    UpdateFormat::Nsis
}

#[cfg(target_os = "macos")]
fn put_in_place(mut installing: Update, package: Vec<u8>) -> Result<(), UpdateError> {
    let replacement = AppReplacement::of(&installing.extract_path)?;
    installing.extract_path = replacement.new_app();
    fs::create_dir(&installing.extract_path)?;
    installing.install(package)?;
    Ok(replacement.finish()?)
}

#[cfg(windows)]
fn put_in_place(installing: Update, package: Vec<u8>) -> Result<(), UpdateError> {
    Ok(installing.install(package)?)
}

#[cfg(target_os = "macos")]
fn open_place(place: &Path) -> io::Result<()> {
    const OPEN_PROGRAM: &str = "/usr/bin/open";
    const AS_A_NEW_COPY: &str = "-n";

    std::process::Command::new(OPEN_PROGRAM)
        .arg(AS_A_NEW_COPY)
        .arg(place)
        .status()
        .map(|_| ())
}

#[cfg(windows)]
const fn open_place(_place: &Path) -> io::Result<()> {
    Ok(())
}
