use std::fs;
use std::path::{Path, PathBuf};

use omegaterm_engine::git_changes::GitChanges;
use tempfile::TempDir;

use crate::real_repository::{change_first_file, clone_repository, commit, create_repository, git};

const CLEAN: GitChanges = GitChanges {
    has_changed_files: false,
    to_push: 0,
    to_pull: 0,
};
const CHANGED: GitChanges = GitChanges {
    has_changed_files: true,
    ..CLEAN
};

struct TwoCopies {
    _files: TempDir,
    original: PathBuf,
    copy: PathBuf,
}

impl TwoCopies {
    fn new() -> Self {
        let files = TempDir::new().unwrap();
        let original = files.path().join("original");
        let copy = files.path().join("copy");
        create_repository(&original);
        clone_repository(&original, &copy);
        Self {
            _files: files,
            original,
            copy,
        }
    }
}

fn changes_in(repository: &Path) -> GitChanges {
    GitChanges::read(repository).unwrap()
}

#[test]
fn changed_and_untracked_files_are_found() {
    let files = TempDir::new().unwrap();
    let repository = files.path();
    create_repository(repository);
    assert_eq!(changes_in(repository), CLEAN);

    let new_file = repository.join("new-file");
    fs::write(&new_file, "").unwrap();
    assert_eq!(changes_in(repository), CHANGED);

    fs::remove_file(new_file).unwrap();
    assert_eq!(changes_in(repository), CLEAN);
    change_first_file(repository);
    assert_eq!(changes_in(repository), CHANGED);
}

#[test]
fn commits_to_push_and_to_pull_are_counted() {
    let copies = TwoCopies::new();
    assert_eq!(changes_in(&copies.copy), CLEAN);

    commit(&copies.copy, "second");
    commit(&copies.copy, "third");
    commit(&copies.original, "from someone else");
    git(&copies.copy, &["fetch", "--quiet"]);

    let changes = GitChanges {
        to_push: 2,
        to_pull: 1,
        ..CLEAN
    };
    assert_eq!(changes_in(&copies.copy), changes);
}

#[test]
fn a_repository_cannot_start_a_program_as_its_file_watcher() {
    let files = TempDir::new().unwrap();
    let repository = files.path();
    create_repository(repository);
    let mark = repository.join(".git/watcher-was-started");
    let watcher = format!("touch '{}'; false", mark.display());
    git(repository, &["config", "core.fsmonitor", &watcher]);

    assert_eq!(changes_in(repository), CLEAN);
    assert!(!mark.exists());
}

#[test]
fn a_folder_that_git_cannot_read_has_no_known_changes() {
    let files = TempDir::new().unwrap();
    assert_eq!(GitChanges::read(files.path()), None);
    assert_eq!(GitChanges::read(&files.path().join("missing")), None);
}

#[test]
fn an_answer_from_a_shell_is_understood() {
    let answer = |words: &[&str]| {
        let words: Vec<String> = words.iter().map(|word| (*word).into()).collect();
        GitChanges::in_answer(&words)
    };
    let everything = GitChanges {
        has_changed_files: true,
        to_push: 2,
        to_pull: 1,
    };
    assert_eq!(answer(&["changed", "+2", "-1"]), Some(everything));
    assert_eq!(answer(&["clean", "", ""]), Some(CLEAN));
    assert_eq!(answer(&["clean", "+x", "-"]), Some(CLEAN));
    assert_eq!(answer(&["unknown", "", ""]), None);
    assert_eq!(answer(&[]), None);
}
