use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::str::Chars;

use crate::contract::shells::Platform;
use crate::git_branch::{MAIN_REPOSITORY_FILE, REPOSITORY_NAME, RepositoryAround, shared_files_of};
use crate::network_paths::UntrustedPath;

const HEAD_FILE: &str = "HEAD";
const SHARED_SETTINGS_FILE: &str = "config";
const OWN_SETTINGS_FILE: &str = "config.worktree";
const OBJECTS_FOLDER: &str = "objects";
const OTHER_OBJECTS_FILE: &str = "info/alternates";
const SECTIONS_THAT_NAME_A_PROGRAM: [&str; 2] = ["[filter", "[include"];
const SETTINGS_THAT_NAME_A_PLACE: [&str; 3] = ["worktree", "attributesfile", "excludesfile"];
const SETTING_SEPARATOR: char = '=';
const OPTIONAL_PLACE_START: &str = ":(optional)";
const COMMENT_START: char = '#';
const QUOTE: char = '"';
const ESCAPE: char = '\\';

pub fn names_a_program(folder: &Path, platform: Platform) -> bool {
    let has_a_pointer_that_is_no_text = folder
        .ancestors()
        .any(|ancestor| is_a_file_that_is_no_text(&ancestor.join(REPOSITORY_NAME)));
    let has_a_refused_repository = possible_repositories(folder, platform)
        .iter()
        .any(|repository| is_refused_repository(repository, platform));
    has_a_pointer_that_is_no_text || has_a_refused_repository
}

fn possible_repositories(folder: &Path, platform: Platform) -> Vec<PathBuf> {
    let has_a_head = folder.join(HEAD_FILE).symlink_metadata().is_ok();
    let folder_itself = has_a_head.then(|| folder.to_path_buf());
    let found = match RepositoryAround::of(folder, platform) {
        RepositoryAround::Found(copy) => Some(copy.repository),
        RepositoryAround::Nowhere | RepositoryAround::Refused(_) => None,
    };
    found.into_iter().chain(folder_itself).collect()
}

fn is_refused_repository(repository: &Path, platform: Platform) -> bool {
    if is_a_file_that_is_no_text(&repository.join(MAIN_REPOSITORY_FILE)) {
        return true;
    }
    let Some(shared_files) = shared_files_of(repository, platform) else {
        return true;
    };
    let settings = RepositorySettings {
        repository,
        platform,
    };
    let has_refused_settings = [
        shared_files.join(SHARED_SETTINGS_FILE),
        repository.join(OWN_SETTINGS_FILE),
    ]
    .iter()
    .any(|file| is_refused_file(file, |text| settings.are_refused(text)));
    has_refused_settings || has_refused_other_objects(&shared_files, platform)
}

fn is_refused_file(file: &Path, refuses: impl FnOnce(&str) -> bool) -> bool {
    match fs::read_to_string(file) {
        Ok(text) => refuses(&text),
        Err(error) => !matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory),
    }
}

fn is_a_file_that_is_no_text(file: &Path) -> bool {
    file.is_file() && is_refused_file(file, |_| false)
}

#[derive(Clone, Copy)]
struct RepositorySettings<'repository> {
    repository: &'repository Path,
    platform: Platform,
}

impl RepositorySettings<'_> {
    fn are_refused(self, text: &str) -> bool {
        let small_letters = text.to_ascii_lowercase();
        let names_a_section = SECTIONS_THAT_NAME_A_PROGRAM
            .iter()
            .any(|section| small_letters.contains(section));
        let names_a_refused_place = without_quotes_and_joins(text)
            .lines()
            .any(|line| self.names_a_refused_place(line));
        names_a_section || names_a_refused_place
    }

    fn names_a_refused_place(self, line: &str) -> bool {
        line.match_indices(SETTING_SEPARATOR)
            .any(|(position, separator)| {
                let name = &line[..position];
                let place = &line[position + separator.len()..];
                is_name_of_a_place(name) && !self.may_be_looked_up(place)
            })
    }

    fn may_be_looked_up(self, written_place: &str) -> bool {
        let place = written_place
            .trim()
            .trim_start_matches(OPTIONAL_PLACE_START);
        let untrusted_path = UntrustedPath {
            path: Path::new(place),
            current_folder: Some(self.repository),
        };
        untrusted_path.may_be_looked_up(self.platform)
    }
}

fn is_name_of_a_place(name: &str) -> bool {
    let name = name.trim().to_ascii_lowercase();
    SETTINGS_THAT_NAME_A_PLACE
        .iter()
        .any(|setting| name.ends_with(setting))
}

fn without_quotes_and_joins(settings: &str) -> String {
    let settings = settings.replace("\r\n", "\n");
    let mut characters = settings.chars();
    let mut plain_text = String::new();
    while let Some(character) = characters.next() {
        plain_text.extend(plain_character(character, &mut characters));
    }
    plain_text
}

fn plain_character(character: char, following: &mut Chars<'_>) -> Option<char> {
    if character == QUOTE {
        return None;
    }
    if character != ESCAPE {
        return Some(character);
    }
    following.next().filter(|escaped| *escaped != '\n')
}

fn has_refused_other_objects(shared_files: &Path, platform: Platform) -> bool {
    if platform == Platform::Mac {
        return false;
    }
    let objects = shared_files.join(OBJECTS_FOLDER);
    let list = objects.join(OTHER_OBJECTS_FILE);
    let settings = RepositorySettings {
        repository: &objects,
        platform,
    };
    is_refused_file(&list, |text| {
        text.lines()
            .any(|line| is_refused_other_objects(line, settings))
    })
}

fn is_refused_other_objects(line: &str, settings: RepositorySettings<'_>) -> bool {
    if line.is_empty() || line.starts_with(COMMENT_START) {
        return false;
    }
    let is_quoted = line.starts_with(QUOTE);
    if is_quoted || !settings.may_be_looked_up(line) {
        return true;
    }
    let other_objects = settings.repository.join(line);
    other_objects.join(OTHER_OBJECTS_FILE).exists()
}
