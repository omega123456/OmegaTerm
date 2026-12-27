use std::fs;
use std::path::Path;

use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::worktrees::{WorktreeLock, shown_worktree_name};
use omegaterm_engine::git::GitProblem;
use omegaterm_engine::worktrees::listing::{entries_in, worktrees_of, worktrees_on};

use super::sample_repository::SampleRepository;

const LIST: &str = "worktree /code/shop
HEAD 0123456789012345678901234567890123456789
branch refs/heads/main

worktree /worktrees/shop/one
HEAD 0123456789012345678901234567890123456789
branch refs/heads/worktree-one
locked

worktree /worktrees/shop/two
HEAD 0123456789012345678901234567890123456789
detached
locked initializing

";

#[test]
fn the_list_of_git_is_understood() {
    for list in [LIST.to_owned(), LIST.replace('\n', "\r\n")] {
        let entries = entries_in(&list);
        assert_eq!(entries.len(), 3);
        assert!(entries[0].is_main);
        assert!(!entries[1].is_main);
        assert_eq!(entries[0].lock, None);
        assert_eq!(entries[1].branch.as_deref(), Some("worktree-one"));
        assert_eq!(entries[1].shown_name(), "one");
        assert_eq!(entries[1].lock, Some(WorktreeLock::ByGit));
        assert_eq!(entries[2].branch, None);
        assert_eq!(entries[2].shown_name(), "two");
        assert_eq!(entries[2].lock, Some(WorktreeLock::BeingMade));
    }
}

#[test]
fn a_prefix_in_both_the_folder_and_branch_stays_in_the_name() {
    let folder = Path::new("/worktrees/shop/worktree-cleanup");
    let name = shown_worktree_name(Some("worktree-cleanup"), folder);
    assert_eq!(name, "worktree-cleanup");
}

#[test]
fn only_the_known_start_is_left_out_of_a_shown_name() {
    let folder = Path::new("/worktrees/shop/copy");
    let shown = |branch| shown_worktree_name(Some(branch), folder);
    assert_eq!(shown("worktree-otter"), "otter");
    assert_eq!(shown("worktree-"), "worktree-");
    assert_eq!(shown("feature/worktree-otter"), "feature/worktree-otter");
    assert_eq!(shown_worktree_name(None, folder), "copy");
}

#[test]
fn a_worktree_without_its_folder_is_still_listed() {
    let shop = SampleRepository::new();
    let folder = shop.worktree_folder("gone");
    shop.git(&["worktree", "add", "--quiet", &folder.to_string_lossy()]);
    assert!(!worktrees_of(&shop.folder).unwrap()[1].is_folder_missing);

    fs::remove_dir_all(&folder).unwrap();

    let worktrees = worktrees_of(&shop.folder).unwrap();
    assert!(worktrees[1].is_folder_missing);
    assert_eq!(worktrees[1].branch.as_deref(), Some("gone"));
}

#[test]
fn a_record_of_a_worktree_on_another_computer_stops_the_list_on_windows() {
    for place in [
        b"\\\\host\\share\\.git\n".as_slice(),
        b"\\\\host\\share\\\xff\n",
    ] {
        let shop = SampleRepository::new();
        let record = shop.folder.join(".git/worktrees/away");
        fs::create_dir_all(&record).unwrap();
        fs::write(record.join("gitdir"), place).unwrap();

        let answer = worktrees_on(&shop.folder, Platform::Windows);

        assert_eq!(answer, Err(GitProblem::Refused));
    }
}
