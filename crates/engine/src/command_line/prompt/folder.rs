use std::path::{MAIN_SEPARATOR, Path};

use super::PromptFacts;
use crate::project::{HOME_MARK, readable};

const SEPARATOR_ELSEWHERE: char = '/';
const HIDDEN_NAME_START: char = '.';
const DRIVE_END: char = ':';

pub fn short_folder_elsewhere(folder: &Path, home: &Path) -> String {
    let folder = with_slashes(folder);
    let home = with_slashes(home);
    let inside_home = folder
        .strip_prefix(&home)
        .filter(|rest| rest.is_empty() || rest.starts_with(SEPARATOR_ELSEWHERE))
        .filter(|_| !home.is_empty());
    inside_home.map_or_else(|| folder.clone(), |rest| format!("{HOME_MARK}{rest}"))
}

fn with_slashes(folder: &Path) -> String {
    readable(folder.as_os_str()).replace('\\', "/")
}

fn short_folder_here(folder: &Path, home: &Path) -> String {
    let Ok(inside_home) = folder.strip_prefix(home) else {
        return readable(folder.as_os_str());
    };
    let is_home = inside_home.as_os_str().is_empty();
    if is_home {
        return HOME_MARK.into();
    }
    readable(Path::new(HOME_MARK).join(inside_home).as_os_str())
}

pub(super) struct ShownPath {
    text: String,
    separator: char,
}

impl ShownPath {
    pub fn of(facts: &PromptFacts) -> Self {
        if facts.is_elsewhere {
            return Self {
                text: short_folder_elsewhere(&facts.folder, &facts.home),
                separator: SEPARATOR_ELSEWHERE,
            };
        }
        Self {
            text: short_folder_here(&facts.folder, &facts.home),
            separator: MAIN_SEPARATOR,
        }
    }

    pub fn whole(self) -> String {
        self.text
    }

    pub fn with_short_parents(self) -> String {
        let Some((parents, name)) = self.text.rsplit_once(self.separator) else {
            return self.text;
        };
        let short_parents = parents.split(self.separator).map(first_letter);
        short_parents
            .chain([name.to_owned()])
            .collect::<Vec<_>>()
            .join(&self.separator.to_string())
    }

    pub fn last_name(self) -> String {
        let path = self.text.trim_end_matches(self.separator);
        let name = path.rsplit_once(self.separator).map(|(_, name)| name);
        name.map(Into::into).unwrap_or(self.text)
    }
}

fn first_letter(name: &str) -> String {
    if name.ends_with(DRIVE_END) {
        return name.into();
    }
    let dots = name
        .chars()
        .take_while(|character| *character == HIDDEN_NAME_START)
        .count();
    name.chars().take(dots + 1).collect()
}
