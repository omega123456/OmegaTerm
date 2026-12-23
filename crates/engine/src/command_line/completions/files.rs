use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::path::{MAIN_SEPARATOR, MAIN_SEPARATOR_STR, Path, PathBuf};

use super::{FoundCompletions, MOST_COMPLETIONS, plain_completion};
use crate::contract::snapshot::Completion;
use crate::shells::cmd::BUILT_IN_COMMANDS;

const QUOTE: char = '"';
const PATH_SEPARATORS: [char; 2] = ['/', '\\'];
const COMMAND_SEPARATORS: [char; 3] = ['&', '|', '('];
const BATCH_FILE_ENDINGS: [&str; 3] = ["cmd", "bat", "ps1"];
const EXE_FILE_ENDINGS: [&str; 1] = ["exe"];
const PROGRAM_ENDINGS: [&str; 4] = ["exe", "cmd", "bat", "com"];

#[derive(Clone, Debug, Default)]
pub struct FilePlaces {
    pub folder: PathBuf,
    pub program_folders: Vec<PathBuf>,
}

pub fn complete(before_cursor: &str, places: &FilePlaces) -> FoundCompletions {
    let word = LastWord::of(before_cursor);
    let mut items: BTreeSet<String> = word.files(&places.folder).into_iter().collect();
    if word.is_command && !word.has_folder() {
        items.extend(programs(&places.program_folders, &word.text));
    }
    let length = word.length_with_quote();
    FoundCompletions {
        start: before_cursor.chars().count() - length,
        length,
        items: items
            .into_iter()
            .take(MOST_COMPLETIONS)
            .map(|item| completion(&item))
            .collect(),
    }
}

pub fn programs(folders: &[PathBuf], start: &str) -> Vec<String> {
    let built_in = BUILT_IN_COMMANDS.iter().map(ToString::to_string);
    let installed = folders.iter().flat_map(|folder| programs_in(folder));
    built_in
        .chain(installed)
        .filter(|name| starts_with(name, start))
        .collect()
}

pub fn batch_files_in(folder: &Path) -> Vec<String> {
    names_with_ending(folder, &BATCH_FILE_ENDINGS)
}

pub fn exe_files_in(folder: &Path) -> Vec<String> {
    names_with_ending(folder, &EXE_FILE_ENDINGS)
}

pub fn programs_in(folder: &Path) -> Vec<String> {
    names_with_ending(folder, &PROGRAM_ENDINGS)
}

fn names_with_ending(folder: &Path, endings: &[&str]) -> Vec<String> {
    let Ok(files) = fs::read_dir(folder) else {
        return Vec::new();
    };
    files
        .flatten()
        .filter_map(|file| name_with_ending(&file.path(), endings))
        .collect()
}

fn name_with_ending(file: &Path, endings: &[&str]) -> Option<String> {
    let ending = file.extension()?.to_str()?;
    let is_wanted = endings
        .iter()
        .any(|wanted| wanted.eq_ignore_ascii_case(ending));
    file.file_stem()
        .and_then(OsStr::to_str)
        .filter(|_| is_wanted)
        .map(Into::into)
}

struct LastWord {
    text: String,
    is_quoted: bool,
    is_command: bool,
}

impl LastWord {
    fn of(before_cursor: &str) -> Self {
        let start = start_of_last_word(before_cursor);
        let word = &before_cursor[start..];
        let before = before_cursor[..start].trim_end();
        Self {
            text: word.trim_start_matches(QUOTE).into(),
            is_quoted: word.starts_with(QUOTE),
            is_command: before.is_empty() || before.ends_with(COMMAND_SEPARATORS),
        }
    }

    fn length_with_quote(&self) -> usize {
        self.text.chars().count() + usize::from(self.is_quoted)
    }

    fn has_folder(&self) -> bool {
        self.text.contains(PATH_SEPARATORS)
    }

    fn files(&self, folder: &Path) -> Vec<String> {
        let name_start = self
            .text
            .rfind(PATH_SEPARATORS)
            .map_or(0, |separator| separator + 1);
        let typed_folder = &self.text[..name_start];
        let typed_name = &self.text[name_start..];
        let Ok(files) = fs::read_dir(folder.join(readable_folder(typed_folder))) else {
            return Vec::new();
        };
        files
            .flatten()
            .filter_map(|file| named_file(&file.path()))
            .filter(|name| starts_with(name, typed_name))
            .map(|name| format!("{typed_folder}{name}"))
            .collect()
    }
}

fn readable_folder(typed: &str) -> String {
    typed.replace(PATH_SEPARATORS, MAIN_SEPARATOR_STR)
}

fn start_of_last_word(text: &str) -> usize {
    let mut start = 0;
    let mut is_quoted = false;
    for (position, character) in text.char_indices() {
        let ends_word = character == ' ' || COMMAND_SEPARATORS.contains(&character);
        if ends_word && !is_quoted {
            start = position + character.len_utf8();
        }
        is_quoted ^= character == QUOTE;
    }
    start
}

fn named_file(file: &Path) -> Option<String> {
    let name = file.file_name()?.to_str()?;
    if file.is_dir() {
        return Some(format!("{name}{MAIN_SEPARATOR}"));
    }
    Some(name.into())
}

fn starts_with(name: &str, start: &str) -> bool {
    name.to_lowercase().starts_with(&start.to_lowercase())
}

fn completion(item: &str) -> Completion {
    if item.contains(' ') {
        return plain_completion(format!("{QUOTE}{item}{QUOTE}"));
    }
    plain_completion(item)
}
