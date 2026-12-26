use std::fs;

use omegaterm_engine::contract::worktrees::{
    BranchEnd, RemovalProblem, WantedRemoval, WorktreeEntry,
};
use omegaterm_engine::worktrees::removing::{Removal, RemovalRule};

use super::sample_repository::SampleRepository;
use crate::real_repository::{change_first_file, commit, git};

fn wanted(shop: &SampleRepository, worktree: &WorktreeEntry) -> WantedRemoval {
    WantedRemoval {
        main_folder: shop.folder.clone(),
        worktree: worktree.clone(),
        panes: Vec::new(),
        is_forced: false,
        deletes_branch: false,
    }
}

fn forced(shop: &SampleRepository, worktree: &WorktreeEntry) -> WantedRemoval {
    WantedRemoval {
        is_forced: true,
        ..wanted(shop, worktree)
    }
}

fn with_branch(shop: &SampleRepository, worktree: &WorktreeEntry) -> WantedRemoval {
    WantedRemoval {
        deletes_branch: true,
        ..wanted(shop, worktree)
    }
}

fn remove(shop: &SampleRepository, wanted: &WantedRemoval) -> Result<BranchEnd, RemovalProblem> {
    remove_by(shop, wanted, RemovalRule::AsAgreed)
}

fn remove_by(
    shop: &SampleRepository,
    wanted: &WantedRemoval,
    rule: RemovalRule,
) -> Result<BranchEnd, RemovalProblem> {
    Removal {
        rule,
        wanted,
        setting: &shop.setting,
        home: &shop.home,
    }
    .run()
}

#[test]
fn bulk_removal_leaves_new_files_even_if_the_request_says_force() {
    let shop = SampleRepository::new();
    let otter = shop.add_worktree("otter");
    let wanted = forced(&shop, &otter);
    let new_file = otter.folder.join("new-file");
    fs::write(&new_file, "keep this").unwrap();

    let result = remove_by(&shop, &wanted, RemovalRule::OnlyIfAllInMain);

    assert_eq!(
        result,
        Err(RemovalProblem::HasNewChanges(shop.contents_of(&otter)))
    );
    assert!(new_file.is_file());
}

#[test]
fn bulk_removal_leaves_commits_missing_from_main() {
    let shop = SampleRepository::new();
    let otter = shop.add_worktree("otter");
    let wanted = with_branch(&shop, &otter);
    commit(&otter.folder, "only here");

    let result = remove_by(&shop, &wanted, RemovalRule::OnlyIfAllInMain);

    assert_eq!(
        result,
        Err(RemovalProblem::HasNewChanges(shop.contents_of(&otter)))
    );
    assert!(otter.folder.is_dir());
    assert!(shop.has_branch("otter"));
}

#[test]
fn bulk_removal_leaves_a_worktree_that_is_now_missing() {
    let shop = SampleRepository::new();
    let otter = shop.add_worktree("otter");
    let wanted = with_branch(&shop, &otter);
    fs::remove_dir_all(&otter.folder).unwrap();

    let result = remove_by(&shop, &wanted, RemovalRule::OnlyIfAllInMain);

    assert_eq!(result, Err(RemovalProblem::NoAnswer));
    assert!(shop.has_branch("otter"));
}

#[test]
fn bulk_removal_can_delete_a_merged_branch_when_requested() {
    let shop = SampleRepository::new();
    let otter = shop.add_worktree("otter");

    let result = remove_by(
        &shop,
        &with_branch(&shop, &otter),
        RemovalRule::OnlyIfAllInMain,
    );

    assert_eq!(result, Ok(BranchEnd::Deleted));
    assert!(!otter.folder.is_dir());
    assert!(!shop.has_branch("otter"));
}

#[test]
fn a_clean_worktree_goes_and_its_branch_stays() {
    let shop = SampleRepository::new();
    let otter = shop.add_worktree("otter");
    let heron = shop.add_worktree("heron");
    let project_folder = otter.folder.parent().unwrap();

    assert_eq!(remove(&shop, &wanted(&shop, &otter)), Ok(BranchEnd::Kept));

    assert!(!otter.folder.exists());
    assert_eq!(shop.listed(&otter.folder), None);
    assert!(shop.has_branch("otter"));
    assert!(project_folder.exists());

    remove(&shop, &wanted(&shop, &heron)).unwrap();
    assert!(!project_folder.exists());
}

#[test]
fn a_merged_branch_can_go_too() {
    let shop = SampleRepository::new();
    let otter = shop.add_worktree("otter");

    let end = remove(&shop, &with_branch(&shop, &otter));

    assert_eq!(end, Ok(BranchEnd::Deleted));
    assert!(!shop.has_branch("otter"));
}

#[test]
fn an_unmerged_branch_is_always_kept() {
    let shop = SampleRepository::new();
    let otter = shop.add_worktree("otter");
    commit(&otter.folder, "only here");

    let end = remove(&shop, &with_branch(&shop, &otter));

    assert_eq!(end, Ok(BranchEnd::KeptByGit));
    assert!(!otter.folder.exists());
    assert!(shop.has_branch("otter"));
}

#[test]
fn a_changed_worktree_goes_only_by_force() {
    let shop = SampleRepository::new();
    let otter = shop.add_worktree("otter");
    change_first_file(&otter.folder);

    let refused = remove(&shop, &wanted(&shop, &otter));

    let contents = shop.contents_of(&otter);
    assert_eq!(refused, Err(RemovalProblem::HasNewChanges(contents)));
    assert!(otter.folder.exists());

    assert_eq!(remove(&shop, &forced(&shop, &otter)), Ok(BranchEnd::Kept));
    assert!(!otter.folder.exists());
}

#[test]
fn a_locked_worktree_stays_even_by_force() {
    let shop = SampleRepository::new();
    let otter = shop.add_worktree("otter");
    shop.git(&["worktree", "lock", &otter.folder.to_string_lossy()]);

    let refused = remove(&shop, &forced(&shop, &otter));

    assert_eq!(refused, Err(RemovalProblem::Locked));
    assert!(otter.folder.exists());
}

#[test]
fn a_worktree_whose_folder_is_gone_is_forgotten() {
    let shop = SampleRepository::new();
    let otter = shop.add_worktree("otter");
    let heron = shop.add_worktree("heron");
    fs::remove_dir_all(&otter.folder).unwrap();
    fs::remove_dir_all(&heron.folder).unwrap();

    remove(&shop, &wanted(&shop, &otter)).unwrap();

    assert_eq!(shop.listed(&otter.folder), None);
    assert!(shop.listed(&heron.folder).is_some());
}

#[test]
fn a_worktree_that_git_does_not_know_is_left_alone() {
    let shop = SampleRepository::new();
    let otter = shop.add_worktree("otter");
    let elsewhere = WorktreeEntry {
        folder: shop.home.join("photos"),
        ..otter
    };
    fs::create_dir(&elsewhere.folder).unwrap();

    let refused = remove(&shop, &forced(&shop, &elsewhere));

    assert_eq!(refused, Err(RemovalProblem::NoAnswer));
    assert!(elsewhere.folder.exists());
}

#[test]
fn a_shared_folder_for_worktrees_is_never_removed() {
    let shop = SampleRepository::with_worktrees_in("~/worktrees");
    let folder = shop.home.join("worktrees").join("otter");
    let text = folder.to_string_lossy();
    git(&shop.folder, &["worktree", "add", "--quiet", &text]);
    let otter = shop.listed(&folder).unwrap();

    remove(&shop, &wanted(&shop, &otter)).unwrap();

    assert!(shop.home.join("worktrees").exists());
}
