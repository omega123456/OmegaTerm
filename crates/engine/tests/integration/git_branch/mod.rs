use std::fs;
use std::path::Path;

use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::git_branch::{RepositoryAround, WorkingCopy, may_run_git_in};
use tempfile::TempDir;

const PLACES_ON_ANOTHER_COMPUTER: [&str; 4] = [
    r"\\host\share",
    "//host/share",
    r"\\?\UNC\host\share",
    r"\??\UNC\host\share",
];
const PLACE_WITH_A_BYTE_THAT_IS_NO_TEXT: &[u8] = b"\\\\host\\share\\\xff";

fn write_head(repository: &Path, head: &str) {
    fs::create_dir_all(repository).unwrap();
    fs::write(repository.join("HEAD"), head).unwrap();
}

fn working_copy_around(folder: &Path) -> Option<WorkingCopy> {
    match RepositoryAround::of(folder, Platform::current()) {
        RepositoryAround::Found(copy) => Some(copy),
        RepositoryAround::Nowhere | RepositoryAround::Refused(_) => None,
    }
}

fn is_refused_on_windows(folder: &Path, refused_folder: &Path) -> bool {
    let around = RepositoryAround::of(folder, Platform::Windows);
    around == RepositoryAround::Refused(refused_folder.into())
}

fn write_pointer(folder: &Path, place: &[u8]) {
    fs::create_dir_all(folder).unwrap();
    fs::write(folder.join(".git"), [b"gitdir: ", place, b"\n"].concat()).unwrap();
}

fn branch_of(folder: &Path) -> Option<String> {
    let checked_out = working_copy_around(folder).unwrap().checked_out;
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
    assert_eq!(working_copy_around(files.path()), None);
}

#[test]
fn a_working_copy_is_the_folder_that_holds_the_repository() {
    let files = TempDir::new().unwrap();
    let project = files.path().join("omegaTerm");
    let inner = project.join("crates/app");
    fs::create_dir_all(&inner).unwrap();
    write_head(&project.join(".git"), "ref: refs/heads/main\n");

    assert_eq!(working_copy_around(&inner).unwrap().folder, project);
}

#[test]
fn a_folder_called_git_without_a_head_is_no_repository() {
    let files = TempDir::new().unwrap();
    let project = files.path().join("project");
    fs::create_dir_all(project.join(".git")).unwrap();
    write_head(&files.path().join(".git"), "ref: refs/heads/main\n");

    assert_eq!(working_copy_around(&project).unwrap().folder, files.path());
}

#[test]
fn a_git_file_that_names_another_computer_is_refused_on_windows() {
    for place in PLACES_ON_ANOTHER_COMPUTER {
        let files = TempDir::new().unwrap();
        write_pointer(files.path(), place.as_bytes());

        assert!(
            is_refused_on_windows(files.path(), files.path()),
            "for {place}"
        );
    }
}

#[test]
fn a_main_repository_on_another_computer_is_refused_on_windows() {
    for place in PLACES_ON_ANOTHER_COMPUTER {
        let files = TempDir::new().unwrap();
        let repository = files.path().join(".git");
        write_head(&repository, "ref: refs/heads/main\n");
        fs::write(repository.join("commondir"), place).unwrap();

        assert!(
            is_refused_on_windows(files.path(), files.path()),
            "for {place}"
        );
    }
}

#[test]
fn a_git_folder_without_a_head_is_refused_for_its_main_repository() {
    let files = TempDir::new().unwrap();
    let repository = files.path().join(".git");
    fs::create_dir(&repository).unwrap();
    fs::write(repository.join("commondir"), r"\\host\share").unwrap();

    assert!(is_refused_on_windows(files.path(), files.path()));
}

#[test]
fn a_git_file_is_refused_for_its_main_repository_without_a_head() {
    let files = TempDir::new().unwrap();
    let working_folder = files.path().join("extra");
    let repository = files.path().join("its-repository");
    fs::create_dir(&repository).unwrap();
    fs::write(repository.join("commondir"), r"\\host\share").unwrap();
    write_pointer(&working_folder, b"../its-repository");

    assert!(is_refused_on_windows(&working_folder, &working_folder));
}

#[test]
fn a_git_file_with_bytes_that_are_no_text_is_refused_on_windows() {
    let files = TempDir::new().unwrap();
    write_pointer(files.path(), PLACE_WITH_A_BYTE_THAT_IS_NO_TEXT);

    assert!(is_refused_on_windows(files.path(), files.path()));
}

#[test]
fn a_main_repository_with_bytes_that_are_no_text_is_refused_on_windows() {
    let files = TempDir::new().unwrap();
    let repository = files.path().join(".git");
    write_head(&repository, "ref: refs/heads/main\n");
    fs::write(
        repository.join("commondir"),
        PLACE_WITH_A_BYTE_THAT_IS_NO_TEXT,
    )
    .unwrap();

    assert!(is_refused_on_windows(files.path(), files.path()));
}

#[test]
fn a_refused_folder_is_not_passed_over_for_the_repository_above_it() {
    let files = TempDir::new().unwrap();
    let inner = files.path().join("inner");
    write_head(&files.path().join(".git"), "ref: refs/heads/main\n");
    write_pointer(&inner, br"\\host\share");

    assert!(is_refused_on_windows(&inner.join("deeper"), &inner));
}

#[test]
fn a_git_file_with_an_absolute_path_is_followed() {
    let files = TempDir::new().unwrap();
    let repository = files.path().join("elsewhere");
    let working_folder = files.path().join("project");
    write_head(&repository, "ref: refs/heads/apart\n");
    write_pointer(&working_folder, repository.to_string_lossy().as_bytes());

    assert_eq!(branch_of(&working_folder).as_deref(), Some("apart"));
}

#[test]
fn nothing_is_refused_on_the_mac() {
    for place in PLACES_ON_ANOTHER_COMPUTER {
        let files = TempDir::new().unwrap();
        write_pointer(files.path(), place.as_bytes());

        let around = RepositoryAround::of(files.path(), Platform::Mac);

        assert_eq!(around, RepositoryAround::Nowhere, "for {place}");
    }
}

#[test]
fn git_is_not_started_where_it_would_follow_a_refused_file() {
    let files = TempDir::new().unwrap();
    write_pointer(files.path(), br"\\host\share");

    let inner = files.path().join("deeper");

    assert!(!may_run_git_in(&inner, Platform::Windows));
    assert!(may_run_git_in(&inner, Platform::Mac));
}

#[test]
fn git_is_not_started_in_a_bare_repository_that_names_another_computer() {
    let files = TempDir::new().unwrap();
    write_head(files.path(), "ref: refs/heads/main\n");
    fs::write(files.path().join("commondir"), r"\\host\share").unwrap();

    assert!(!may_run_git_in(files.path(), Platform::Windows));
    assert!(!may_run_git_in(
        &files.path().join("deeper"),
        Platform::Windows
    ));
}

#[test]
fn git_is_not_started_below_a_refused_file_above_a_repository_that_git_may_pass_over() {
    let files = TempDir::new().unwrap();
    let inner = files.path().join("inner");
    write_pointer(files.path(), br"\\host\share");
    write_head(&inner.join(".git"), "ref: refs/heads/main\n");

    assert!(!may_run_git_in(&inner, Platform::Windows));
}

#[test]
fn git_is_started_in_an_ordinary_repository() {
    let files = TempDir::new().unwrap();
    write_head(&files.path().join(".git"), "ref: refs/heads/main\n");

    assert!(may_run_git_in(files.path(), Platform::current()));
}
