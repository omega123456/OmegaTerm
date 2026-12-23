use std::path::{Path, PathBuf};

const DRIVE_SEPARATOR: char = ':';
const SLASH: char = '/';
const BACKSLASH: char = '\\';

pub fn posix_path(path: &Path) -> String {
    let slashed = path.to_string_lossy().replace(BACKSLASH, "/");
    let Some((drive, folders)) = slashed.split_once(DRIVE_SEPARATOR) else {
        return slashed;
    };
    if !is_drive_letter(drive) {
        return slashed;
    }
    format!("/{}{folders}", drive.to_lowercase())
}

pub fn windows_path(path: &str) -> PathBuf {
    let without_root = path.trim_start_matches(SLASH);
    let is_network_path = path.starts_with("//");
    let (drive, folders) = without_root.split_once(SLASH).unwrap_or((without_root, ""));
    let names_drive = is_drive_letter(drive.trim_end_matches(DRIVE_SEPARATOR));
    if is_network_path || !names_drive {
        return PathBuf::from(backslashed(path));
    }
    let drive = drive.trim_end_matches(DRIVE_SEPARATOR).to_uppercase();
    PathBuf::from(format!("{drive}:\\{}", backslashed(folders)))
}

pub fn has_drive_letter(path: &str) -> bool {
    path.split_once(DRIVE_SEPARATOR)
        .is_some_and(|(drive, _)| is_drive_letter(drive))
}

fn is_drive_letter(text: &str) -> bool {
    text.len() == 1 && text.chars().all(|letter| letter.is_ascii_alphabetic())
}

fn backslashed(path: &str) -> String {
    path.replace(SLASH, "\\")
}

#[cfg(windows)]
pub fn path_for_fish(path: &Path) -> String {
    posix_path(path)
}

#[cfg(unix)]
pub fn path_for_fish(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[cfg(windows)]
pub fn path_from_fish(path: &str) -> PathBuf {
    windows_path(path)
}

#[cfg(unix)]
pub fn path_from_fish(path: &str) -> PathBuf {
    PathBuf::from(path)
}
