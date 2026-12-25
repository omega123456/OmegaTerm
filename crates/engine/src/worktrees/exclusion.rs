use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Component, Path, PathBuf};

use super::reading::read;
use crate::git::GitProblem;

const PLACE_OF_THE_LIST: [&str; 3] = ["rev-parse", "--git-path", "info/exclude"];
const ANY_WORKTREE: &str = "worktree";
const ESCAPE: char = '\\';
const CHARACTERS_WITH_A_MEANING: [char; 5] = ['*', '?', '[', ']', '\\'];
const FOLDER_MARK: &str = "/";

pub struct FolderInsideRepository<'folder> {
    pub main_folder: &'folder Path,
    pub folder: &'folder Path,
}

impl FolderInsideRepository<'_> {
    pub fn keep_out_of_git_status(&self) {
        let Ok(inside) = self.folder.strip_prefix(self.main_folder) else {
            return;
        };
        if inside.as_os_str().is_empty() || !self.is_shown_by_git() {
            return;
        }
        if let Err(error) = self.exclude(inside) {
            log::warn!(
                "the worktree folder was not excluded from git status: {}",
                error.kind()
            );
        }
    }

    fn is_shown_by_git(&self) -> bool {
        let worktree = self.folder.join(ANY_WORKTREE);
        let worktree = worktree.to_string_lossy();
        let answer = read(
            self.main_folder,
            &["check-ignore", "--quiet", "--", &worktree],
        );
        answer == Err(GitProblem::Refused)
    }

    fn exclude(&self, inside: &Path) -> io::Result<()> {
        let place = read(self.main_folder, &PLACE_OF_THE_LIST)
            .map_err(|_| io::Error::from(io::ErrorKind::NotFound))?;
        let list = self.main_folder.join(place.trim());
        create_folder_around(&list)?;
        let text_until_now = fs::read_to_string(&list).unwrap_or_default();
        let line_end = missing_line_end_of(&text_until_now);
        let mut file = OpenOptions::new().append(true).create(true).open(list)?;
        writeln!(file, "{line_end}{}", pattern_for(inside))
    }
}

fn missing_line_end_of(text: &str) -> &'static str {
    let ends_a_line = text.is_empty() || text.ends_with('\n');
    match ends_a_line {
        true => "",
        false => "\n",
    }
}

fn create_folder_around(file: &Path) -> io::Result<()> {
    fs::create_dir_all(file.parent().map(PathBuf::from).unwrap_or_default())
}

fn pattern_for(inside: &Path) -> String {
    let names: String = inside
        .components()
        .filter_map(|part| match part {
            Component::Normal(name) => Some(name.to_string_lossy()),
            _ => None,
        })
        .map(|name| format!("{FOLDER_MARK}{}", escaped(&name)))
        .collect();
    format!("{names}{FOLDER_MARK}")
}

fn escaped(name: &str) -> String {
    let mut text = String::new();
    for character in name.chars() {
        if CHARACTERS_WITH_A_MEANING.contains(&character) {
            text.push(ESCAPE);
        }
        text.push(character);
    }
    text
}
