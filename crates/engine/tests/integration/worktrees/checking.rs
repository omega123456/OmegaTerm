use std::fs;

use omegaterm_engine::contract::worktrees::{ChangedFile, WorktreeContents, WorktreeState};
use omegaterm_engine::worktrees::checking::changed_files_in;

use super::sample_repository::SampleRepository;
use crate::real_repository::{change_first_file, commit, create_repository, git};

fn changed(path: &str) -> ChangedFile {
    ChangedFile {
        path: path.into(),
        is_new: false,
    }
}

fn new(path: &str) -> ChangedFile {
    ChangedFile {
        path: path.into(),
        is_new: true,
    }
}

#[test]
fn a_fresh_worktree_holds_nothing_that_could_be_lost() {
    let shop = SampleRepository::new();
    let otter = shop.add_worktree("otter");

    let contents = shop.contents_of(&otter);

    let nothing = WorktreeContents {
        main_name: "main".into(),
        ..WorktreeContents::default()
    };
    assert_eq!(contents, nothing);
    assert!(!contents.needs_force());
}

#[test]
fn changed_and_new_files_are_named() {
    let shop = SampleRepository::new();
    let otter = shop.add_worktree("otter");
    change_first_file(&otter.folder);
    fs::write(otter.folder.join("two words"), "").unwrap();
    fs::write(otter.folder.join("staged"), "").unwrap();
    git(&otter.folder, &["add", "staged"]);

    let contents = shop.contents_of(&otter);

    assert_eq!(
        contents.changed_files,
        [changed("first-file"), new("staged"), new("two words")]
    );
    assert!(contents.needs_force());
}

#[test]
fn the_status_of_git_is_understood() {
    let status = " M src/one\0?? two\nlines\0D  three\0";
    assert_eq!(
        changed_files_in(status),
        [changed("src/one"), new("two\nlines"), changed("three")]
    );
    assert_eq!(changed_files_in(""), []);
}

#[test]
fn commits_that_main_does_not_have_are_counted() {
    let shop = SampleRepository::new();
    let otter = shop.add_worktree("otter");
    commit(&otter.folder, "one");
    commit(&otter.folder, "two");

    let contents = shop.contents_of(&otter);

    assert_eq!(contents.commits_not_in_main, 2);
    assert_eq!(contents.commits_on_no_branch, 0);
    assert!(!contents.needs_force());

    shop.git(&["merge", "--quiet", "otter"]);
    assert_eq!(shop.contents_of(&otter).commits_not_in_main, 0);
}

#[test]
fn commits_that_were_merged_on_the_server_are_in_main() {
    let shop = SampleRepository::new();
    let otter = shop.add_worktree("otter");
    commit(&otter.folder, "one");
    shop.git(&["update-ref", "refs/remotes/origin/main", "otter"]);
    shop.git(&[
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/main",
    ]);

    assert_eq!(shop.contents_of(&otter).commits_not_in_main, 0);
}

#[test]
fn commits_without_a_branch_would_be_lost() {
    let shop = SampleRepository::new();
    let otter = shop.add_worktree("otter");
    git(&otter.folder, &["checkout", "--quiet", "--detach"]);
    commit(&otter.folder, "only here");

    let contents = shop.contents_of(&otter);

    assert_eq!(contents.commits_on_no_branch, 1);
    assert!(contents.needs_force());
}

#[test]
fn a_worktree_with_submodules_needs_force() {
    let shop = SampleRepository::new();
    let themes = shop.home.join("code").join("themes");
    create_repository(&themes);
    let allow_files = ["-c", "protocol.file.allow=always", "submodule", "--quiet"];
    let themes = themes.to_string_lossy();
    shop.git(&[&allow_files[..], &["add", &themes, "themes"]].concat());
    commit(&shop.folder, "add themes");
    let otter = shop.add_worktree("otter");
    assert!(!shop.contents_of(&otter).needs_force());

    git(
        &otter.folder,
        &[&allow_files[..], &["update", "--init"]].concat(),
    );

    let contents = shop.contents_of(&otter);
    assert!(contents.has_submodules);
    assert!(contents.needs_force());
}

#[test]
fn a_locked_a_missing_and_an_unknown_worktree_are_told_apart() {
    let shop = SampleRepository::new();
    let otter = shop.add_worktree("otter");
    let folder = otter.folder.to_string_lossy();
    shop.git(&["worktree", "lock", &folder]);
    assert_eq!(shop.state_of(&otter), WorktreeState::Locked);

    shop.git(&["worktree", "unlock", &folder]);
    fs::remove_dir_all(&otter.folder).unwrap();
    assert_eq!(shop.state_of(&otter), WorktreeState::FolderMissing);

    shop.git(&["worktree", "prune"]);
    assert_eq!(shop.state_of(&otter), WorktreeState::Unknown);
}

#[test]
fn a_main_without_a_commit_does_not_hide_locked_or_missing_worktrees() {
    let shop = SampleRepository::new();
    let locked = shop.add_worktree("locked");
    let missing = shop.add_worktree("missing");
    let present = shop.add_worktree("present");
    shop.git(&["worktree", "lock", &locked.folder.to_string_lossy()]);
    fs::remove_dir_all(&missing.folder).unwrap();
    shop.git(&["symbolic-ref", "HEAD", "refs/heads/unborn"]);

    assert_eq!(shop.state_of(&locked), WorktreeState::Locked);
    assert_eq!(shop.state_of(&missing), WorktreeState::FolderMissing);
    assert_eq!(shop.state_of(&present), WorktreeState::Unknown);
}

#[test]
fn a_worktree_that_git_can_not_read_is_unknown() {
    let shop = SampleRepository::new();
    let otter = shop.add_worktree("otter");
    fs::write(otter.folder.join(".git"), "gitdir: /missing").unwrap();
    assert_eq!(shop.state_of(&otter), WorktreeState::Unknown);
}
