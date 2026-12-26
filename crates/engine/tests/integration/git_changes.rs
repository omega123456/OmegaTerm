use std::fs;
use std::path::{Path, PathBuf};

use omegaterm_engine::git_changes::{FoundChanges, GitChanges};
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

fn change_first_file_and_keep_its_size(repository: &Path) {
    fs::write(repository.join("first-file"), "two\n").unwrap();
}

fn set_a_filter_that_leaves_a_mark(repository: &Path, mark: &Path) {
    let filter = format!("touch '{}'; cat", mark.display());
    git(repository, &["config", "filter.marking.clean", &filter]);
    fs::write(repository.join(".gitattributes"), "* filter=marking\n").unwrap();
    change_first_file_and_keep_its_size(repository);
}

fn turn_into_a_repository_of_its_own_files(folder: &Path) {
    let folder_text = folder.to_string_lossy();
    git(folder, &["config", "core.worktree", &folder_text]);
    for entry in fs::read_dir(folder.join(".git")).unwrap() {
        let entry = entry.unwrap();
        fs::rename(entry.path(), folder.join(entry.file_name())).unwrap();
    }
    write_only_a_head(folder);
}

fn write_only_a_head(folder: &Path) {
    fs::create_dir_all(folder.join(".git")).unwrap();
    fs::write(folder.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
}

#[test]
fn a_filter_of_the_repository_is_never_started() {
    let files = TempDir::new().unwrap();
    let repository = files.path().join("shop");
    let mark = files.path().join("filter-was-started");
    create_repository(&repository);
    set_a_filter_that_leaves_a_mark(&repository, &mark);

    let found = FoundChanges::read(&repository);

    assert!(!mark.exists());
    assert_eq!(found, FoundChanges::Refused);
}

#[test]
fn a_folder_that_git_takes_for_a_repository_itself_cannot_start_its_filter() {
    let files = TempDir::new().unwrap();
    let repository = files.path().join("shop");
    let mark = files.path().join("filter-was-started");
    create_repository(&repository);
    set_a_filter_that_leaves_a_mark(&repository, &mark);
    turn_into_a_repository_of_its_own_files(&repository);

    let found = FoundChanges::read(&repository);

    assert!(!mark.exists());
    assert_eq!(found, FoundChanges::Refused);
}

#[test]
fn git_does_not_pass_over_the_checked_repository_to_one_above_it() {
    let files = TempDir::new().unwrap();
    let above = files.path().join("above");
    let inner = above.join("inner");
    let mark = files.path().join("filter-was-started");
    create_repository(&above);
    set_a_filter_that_leaves_a_mark(&above, &mark);
    write_only_a_head(&inner);

    let found = FoundChanges::read(&inner);

    assert!(!mark.exists());
    assert_eq!(found, FoundChanges::Unknown);
}

#[test]
fn changes_are_known_in_a_worktree_and_in_a_submodule() {
    let files = TempDir::new().unwrap();
    let repository = files.path().join("shop");
    let library = files.path().join("library");
    create_repository(&repository);
    create_repository(&library);
    let library_text = library.to_string_lossy();
    git(
        &repository,
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "add",
            "--quiet",
            &library_text,
            "library",
        ],
    );
    commit(&repository, "with a library");
    git(&repository, &["worktree", "add", "--quiet", "../other"]);

    assert_eq!(changes_in(&repository), CLEAN);
    assert_eq!(changes_in(&repository.join("library")), CLEAN);
    assert_eq!(changes_in(&files.path().join("other")), CLEAN);
}

#[cfg(unix)]
#[test]
fn changes_are_known_through_a_linked_folder() {
    let files = TempDir::new().unwrap();
    let repository = files.path().join("deeper/shop");
    let link = files.path().join("link");
    create_repository(&repository);
    std::os::unix::fs::symlink(&repository, &link).unwrap();

    assert_eq!(changes_in(&link), CLEAN);
}

#[test]
fn a_folder_that_git_cannot_read_has_no_known_changes() {
    let files = TempDir::new().unwrap();
    assert_eq!(GitChanges::read(files.path()), None);
    assert_eq!(GitChanges::read(&files.path().join("missing")), None);
}

#[test]
fn a_shell_can_answer_that_it_did_not_start_git() {
    let found = FoundChanges::in_answer(&["refused".into()]);

    assert_eq!(found, FoundChanges::Refused);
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
