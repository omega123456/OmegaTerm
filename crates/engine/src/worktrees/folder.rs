use std::fs;
use std::path::{Path, PathBuf};

use crate::contract::worktrees::WorktreeFolder;

const REPLACEMENT: char = '-';
const MOST_CHARACTERS: usize = 40;
const FIRST_NUMBER_BESIDE_A_TAKEN_NAME: usize = 2;
const CHARACTERS_WINDOWS_REFUSES: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
const NAMES_OF_DEVICES: [&str; 4] = ["con", "prn", "aux", "nul"];
const NAMES_OF_NUMBERED_DEVICES: [&str; 2] = ["com", "lpt"];
const ENDING_BESIDE_A_DEVICE: &str = "-branch";
const EXTENSION_START: char = '.';
const BARE_REPOSITORY_ENDING: &str = ".git";

pub struct WorktreePlaces<'places> {
    pub setting: &'places WorktreeFolder,
    pub main_folder: &'places Path,
    pub home: &'places Path,
}

impl WorktreePlaces<'_> {
    pub fn folder(&self) -> PathBuf {
        let project = project_folder_name(self.main_folder);
        let text = self
            .setting
            .as_str()
            .replace(WorktreeFolder::PROJECT, &project);
        let wanted = Path::new(&text);
        let folder = wanted.strip_prefix(WorktreeFolder::HOME).map_or_else(
            |_| self.main_folder.join(wanted),
            |below_home| self.home.join(below_home),
        );
        folder.components().collect()
    }
}

pub fn project_folder_name(main_folder: &Path) -> String {
    let name = main_folder.file_name().unwrap_or_default();
    let name = name.to_string_lossy();
    let name = name.strip_suffix(BARE_REPOSITORY_ENDING).unwrap_or(&name);
    usable_name(name)
}

pub fn folder_name_of(branch: &str) -> String {
    let short: String = usable_name(branch).chars().take(MOST_CHARACTERS).collect();
    let name = short.trim_end_matches([REPLACEMENT, EXTENSION_START]);
    if is_name_of_a_device(name) {
        return format!("{name}{ENDING_BESIDE_A_DEVICE}");
    }
    name.into()
}

pub fn free_name(wanted: String, taken: &[String]) -> String {
    let is_free = |name: &String| !taken.iter().any(|other| is_same_name(other, name));
    if is_free(&wanted) {
        return wanted;
    }
    (FIRST_NUMBER_BESIDE_A_TAKEN_NAME..)
        .map(|number| format!("{wanted}{REPLACEMENT}{number}"))
        .find(is_free)
        .unwrap_or(wanted)
}

pub fn is_same_name(one: &str, other: &str) -> bool {
    one.to_lowercase() == other.to_lowercase()
}

pub fn is_name_of_a_device(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let stem = name.split(EXTENSION_START).next().unwrap_or_default();
    NAMES_OF_DEVICES.contains(&stem) || is_name_of_a_numbered_device(stem)
}

fn is_name_of_a_numbered_device(name: &str) -> bool {
    let mut numbers = NAMES_OF_NUMBERED_DEVICES
        .iter()
        .filter_map(|device| name.strip_prefix(device));
    numbers.any(|number| matches!(number.as_bytes(), [b'1'..=b'9']))
}

fn usable_name(text: &str) -> String {
    text.chars()
        .map(|character| match character {
            _ if CHARACTERS_WINDOWS_REFUSES.contains(&character) => REPLACEMENT,
            _ if character.is_control() => REPLACEMENT,
            _ => character,
        })
        .collect()
}

pub fn names_in(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect()
}

pub fn real_folder(folder: &Path) -> PathBuf {
    let real = fs::canonicalize(folder).unwrap_or_else(|_| folder.into());
    without_verbatim_start(real).components().collect()
}

#[cfg(windows)]
fn without_verbatim_start(folder: PathBuf) -> PathBuf {
    use std::path::{Component, Prefix};

    const VERBATIM_START: &str = r"\\?\";
    let is_on_a_drive = matches!(
        folder.components().next(),
        Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::VerbatimDisk(_))
    );
    if !is_on_a_drive {
        return folder;
    }
    let text = folder.to_string_lossy();
    text.strip_prefix(VERBATIM_START).unwrap_or(&text).into()
}

#[cfg(unix)]
const fn without_verbatim_start(folder: PathBuf) -> PathBuf {
    folder
}
