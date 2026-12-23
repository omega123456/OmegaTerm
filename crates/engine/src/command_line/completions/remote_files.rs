use std::collections::BTreeSet;
use std::path::Path;

use super::posix_words::PosixWord;
use super::{FoundCompletions, MOST_COMPLETIONS, plain_completion};

const HOME_MARK: &str = "~";
const FOLDER_END: char = '/';

pub fn start_of_path(before_cursor: &str, home: &Path) -> String {
    let word = PosixWord::before_cursor(before_cursor);
    let inside_home = word
        .text
        .strip_prefix(HOME_MARK)
        .filter(|rest| word.starts_at_home && rest.starts_with(FOLDER_END));
    if let Some(inside_home) = inside_home {
        return format!("{}{inside_home}", home.to_string_lossy());
    }
    word.text
}

pub fn from_names(before_cursor: &str, names: &BTreeSet<String>) -> Option<FoundCompletions> {
    let word = PosixWord::before_cursor(before_cursor);
    let is_name = word.is_command && !word.text.is_empty() && !word.text.contains(FOLDER_END);
    if !is_name {
        return None;
    }
    let matching = names.iter().filter(|name| name.starts_with(&word.text));
    let found = found(before_cursor, &word, matching.cloned());
    (!found.items.is_empty()).then_some(found)
}

pub fn from_files(before_cursor: &str, files: Vec<String>) -> FoundCompletions {
    let word = PosixWord::before_cursor(before_cursor);
    let folder = word.folder().to_owned();
    let paths = files
        .into_iter()
        .filter(|name| !name.contains(char::is_control))
        .map(|name| format!("{folder}{name}"));
    found(before_cursor, &word, paths)
}

fn found(
    before_cursor: &str,
    word: &PosixWord,
    texts: impl Iterator<Item = String>,
) -> FoundCompletions {
    FoundCompletions {
        start: before_cursor.chars().count() - word.typed_length,
        length: word.typed_length,
        items: texts
            .take(MOST_COMPLETIONS)
            .map(|text| plain_completion(word.written(&text)))
            .collect(),
    }
}
