use std::fs;
use std::path::Path;

use omegaterm_engine::git_branch::branch_of;
use tempfile::TempDir;

fn write_head(repository: &Path, head: &str) {
    fs::create_dir_all(repository).unwrap();
    fs::write(repository.join("HEAD"), head).unwrap();
}

#[test]
fn a_folder_inside_a_repository_has_its_branch() {
    let files = TempDir::new().unwrap();
    let inner = files.path().join("one/two");
    fs::create_dir_all(&inner).unwrap();
    write_head(&files.path().join(".git"), "ref: refs/heads/feature/tabs\n");

    assert_eq!(branch_of(&inner).as_deref(), Some("feature/tabs"));
}

#[test]
fn a_single_commit_is_shown_shortened() {
    let files = TempDir::new().unwrap();
    let head = "50c44b7c03c8a3298dc838b8768973e2020b9ed6\n";
    write_head(&files.path().join(".git"), head);

    assert_eq!(branch_of(files.path()).as_deref(), Some("50c44b7"));
}

#[test]
fn an_extra_working_folder_has_its_own_branch() {
    let files = TempDir::new().unwrap();
    let working_folder = files.path().join("extra");
    fs::create_dir(&working_folder).unwrap();
    write_head(
        &files.path().join("main/worktrees/extra"),
        "ref: refs/heads/fix\n",
    );
    fs::write(
        working_folder.join(".git"),
        "gitdir: ../main/worktrees/extra\n",
    )
    .unwrap();

    assert_eq!(branch_of(&working_folder).as_deref(), Some("fix"));
}

#[test]
fn a_folder_outside_every_repository_has_no_branch() {
    let files = TempDir::new().unwrap();
    assert_eq!(branch_of(files.path()), None);
}
