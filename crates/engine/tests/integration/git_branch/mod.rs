use std::fs;
use std::path::Path;

use omegaterm_engine::git_branch::WorkingCopy;
use tempfile::TempDir;

fn write_head(repository: &Path, head: &str) {
    fs::create_dir_all(repository).unwrap();
    fs::write(repository.join("HEAD"), head).unwrap();
}

fn branch_of(folder: &Path) -> Option<String> {
    let checked_out = WorkingCopy::around(folder).unwrap().checked_out;
    checked_out.map(|checked_out| checked_out.text().into())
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
fn a_folder_outside_every_repository_has_no_working_copy() {
    let files = TempDir::new().unwrap();
    assert_eq!(WorkingCopy::around(files.path()), None);
}

#[test]
fn a_working_copy_is_the_folder_that_holds_the_repository() {
    let files = TempDir::new().unwrap();
    let project = files.path().join("omegaTerm");
    let inner = project.join("crates/app");
    fs::create_dir_all(&inner).unwrap();
    write_head(&project.join(".git"), "ref: refs/heads/main\n");

    assert_eq!(WorkingCopy::around(&inner).unwrap().folder, project);
}

#[test]
fn a_folder_called_git_without_a_head_is_no_repository() {
    let files = TempDir::new().unwrap();
    let project = files.path().join("project");
    fs::create_dir_all(project.join(".git")).unwrap();
    write_head(&files.path().join(".git"), "ref: refs/heads/main\n");

    assert_eq!(WorkingCopy::around(&project).unwrap().folder, files.path());
}
