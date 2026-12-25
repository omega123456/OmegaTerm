use std::fs;
use std::path::Path;

use crossbeam_channel::{Receiver, never};
use omegaterm_engine::contract::worktrees::{CreatedWorktree, WantedWorktree, WorktreeProblem};
use omegaterm_engine::worktrees::creating::Creation;

use super::sample_repository::SampleRepository;
use crate::real_repository::{change_first_file, clone_repository, commit, git};

fn create(
    shop: &SampleRepository,
    wanted: &WantedWorktree,
    stop: &Receiver<()>,
) -> Result<CreatedWorktree, WorktreeProblem> {
    Creation {
        wanted,
        setting: &shop.setting,
        home: &shop.home,
        search_path: None,
        stop,
    }
    .run()
}

fn create_called(shop: &SampleRepository, name: &str) -> Result<CreatedWorktree, WorktreeProblem> {
    create(shop, &shop.wanted(name), &never())
}

#[test]
fn a_new_worktree_starts_from_the_commit_in_use() {
    let shop = SampleRepository::new();
    let created = create_called(&shop, "feature/otter").unwrap();

    assert_eq!(created.folder, shop.worktree_folder("feature-otter"));
    assert!(!created.has_hook_failed);
    assert!(created.folder.join("first-file").exists());
    let overview = shop.overview_from(&created.folder).unwrap();
    assert_eq!(overview.start.name, "feature/otter");
    assert_eq!(overview.start.commit, shop.overview().start.commit);
    assert_eq!(overview.place.worktree.as_deref(), Some("feature/otter"));
    assert_eq!(overview.place.main_folder, shop.folder);
}

#[test]
fn a_branch_that_exists_is_checked_out() {
    let shop = SampleRepository::new();
    shop.git(&["checkout", "--quiet", "-b", "fix-scroll"]);
    commit(&shop.folder, "work on the scroll position");
    let its_commit = shop.overview().start.commit;
    shop.git(&["checkout", "--quiet", "main"]);

    let created = create_called(&shop, "fix-scroll").unwrap();

    let overview = shop.overview_from(&created.folder).unwrap();
    assert_eq!(overview.start.commit, its_commit);
}

#[test]
fn a_worktree_can_start_from_another_worktree_without_a_branch() {
    let shop = SampleRepository::new();
    let first = create_called(&shop, "first").unwrap();
    commit(&first.folder, "more work");
    git(&first.folder, &["checkout", "--quiet", "--detach"]);
    let overview = shop.overview_from(&first.folder).unwrap();
    assert_eq!(overview.start.name, overview.start.commit[..7]);
    assert_eq!(overview.place.worktree.as_deref(), Some("first"));

    let wanted = WantedWorktree {
        place: overview.place.clone(),
        ..shop.wanted("second")
    };
    let second = create(&shop, &wanted, &never()).unwrap();

    let second = shop.overview_from(&second.folder).unwrap();
    assert_eq!(second.start.commit, overview.start.commit);
    assert_eq!(second.place.main_folder, shop.folder);
}

#[test]
fn the_overview_counts_changes_and_knows_every_branch() {
    let original = SampleRepository::new();
    original.git(&["branch", "windows-arm"]);
    let copy = original.home.join("code").join("copy");
    clone_repository(&original.folder, &copy);
    change_first_file(&copy);
    fs::create_dir(copy.join("new")).unwrap();
    fs::write(copy.join("new/one"), "").unwrap();
    fs::write(copy.join("new/two"), "").unwrap();

    let overview = original.overview_from(&copy).unwrap();

    assert_eq!(overview.start.name, "main");
    assert_eq!(overview.start.changed_files, Some(3));
    assert_eq!(overview.local_branches, ["main"]);
    assert_eq!(overview.remote_branches, ["main", "windows-arm"]);
    assert_eq!(overview.worktrees.len(), 1);
}

#[test]
fn a_taken_folder_stays_as_it_is_and_leaves_no_branch_behind() {
    let shop = SampleRepository::new();
    let taken = shop.worktree_folder("otter");
    fs::create_dir_all(&taken).unwrap();
    fs::write(taken.join("mine"), "").unwrap();

    let created = create_called(&shop, "otter").unwrap();

    assert_eq!(created.folder, shop.worktree_folder("otter-2"));
    assert!(taken.join("mine").exists());
}

#[test]
fn a_name_that_is_no_longer_free_makes_nothing() {
    let shop = SampleRepository::new();
    let first = create_called(&shop, "otter").unwrap();

    let second = create_called(&shop, "otter");

    assert_eq!(second, Err(WorktreeProblem::NameNotFree));
    assert!(first.folder.exists());
    assert!(shop.has_branch("otter"));
}

#[test]
fn a_repository_without_commits_has_nothing_to_start_from() {
    let shop = SampleRepository::new();
    let empty = shop.home.join("code").join("empty");
    fs::create_dir(&empty).unwrap();
    git(&empty, &["init", "--quiet"]);

    assert_eq!(shop.overview_from(&empty), Err(WorktreeProblem::NoCommits));
}

#[test]
fn a_folder_that_can_not_be_made_is_reported() {
    let shop = SampleRepository::new();
    fs::write(shop.home.join("worktrees"), "a file, not a folder").unwrap();

    assert_eq!(
        create_called(&shop, "otter"),
        Err(WorktreeProblem::FolderNotMade)
    );
    assert!(!shop.has_branch("otter"));
}

fn exclusions(folder: &Path) -> String {
    fs::read_to_string(folder.join(".git/info/exclude")).unwrap_or_default()
}

#[test]
fn a_folder_inside_the_repository_stays_out_of_git_status() {
    let shop = SampleRepository::with_worktrees_in(".copies/of [$project]");
    let lines_before = exclusions(&shop.folder).lines().count();

    let first = create_called(&shop, "one").unwrap();
    create_called(&shop, "two").unwrap();

    assert!(first.folder.starts_with(&shop.folder));
    assert_eq!(shop.overview().start.changed_files, Some(0));
    let exclusions = exclusions(&shop.folder);
    assert!(exclusions.ends_with("/.copies/of \\[shop\\]/\n"));
    assert_eq!(exclusions.lines().count(), lines_before + 1);
}

#[test]
fn a_folder_that_git_ignores_already_is_not_excluded_again() {
    let shop = SampleRepository::with_worktrees_in(".copies");
    shop.write_file(".gitignore", ".copies/\n");
    let before = exclusions(&shop.folder);

    create_called(&shop, "one").unwrap();

    assert_eq!(exclusions(&shop.folder), before);
}

#[cfg(unix)]
mod hooks {
    use std::ffi::OsString;
    use std::os::unix::fs::PermissionsExt as _;
    use std::thread;
    use std::time::{Duration, Instant};

    use crossbeam_channel::bounded;
    use omegaterm_engine::worktrees::listing::worktrees_of;

    use super::*;

    const LONGEST_WAIT: Duration = Duration::from_secs(5);

    fn wait_for(file: &Path) {
        let give_up = Instant::now() + LONGEST_WAIT;
        while !file.exists() {
            assert!(Instant::now() < give_up, "waited in vain for a file");
            thread::sleep(Duration::from_millis(1));
        }
    }

    fn assert_nothing_is_left(shop: &SampleRepository, name: &str) {
        assert!(!shop.worktree_folder(name).exists());
        assert_eq!(worktrees_of(&shop.folder).unwrap().len(), 1);
        assert!(!shop.has_branch(name));
    }

    #[test]
    fn a_failed_hook_still_gives_the_worktree() {
        let shop = SampleRepository::new();
        shop.write_hook("exit 7");

        let created = create_called(&shop, "otter").unwrap();

        assert!(created.has_hook_failed);
        assert!(created.folder.join("first-file").exists());
    }

    #[test]
    fn a_hook_finds_the_programs_of_the_shell() {
        let shop = SampleRepository::new();
        let programs = shop.home.join("programs");
        fs::create_dir(&programs).unwrap();
        let program = programs.join("set-up-for-omegaterm");
        fs::write(&program, "#!/bin/sh\necho ready > set-up\n").unwrap();
        fs::set_permissions(program, fs::Permissions::from_mode(0o700)).unwrap();
        shop.write_hook("set-up-for-omegaterm");
        let mut search_path: OsString = programs.into();
        search_path.push(":/usr/bin:/bin");
        let wanted = shop.wanted("otter");
        let creation = Creation {
            wanted: &wanted,
            setting: &shop.setting,
            home: &shop.home,
            search_path: Some(&search_path),
            stop: &never(),
        };

        let created = creation.run().unwrap();

        assert!(!created.has_hook_failed);
        assert!(created.folder.join("set-up").exists());
    }

    #[test]
    fn stopping_takes_everything_back() {
        let shop = SampleRepository::new();
        let started = shop.home.join("hook-has-started");
        shop.write_hook(&format!("touch '{}'; exec sleep 60", started.display()));
        let wanted = shop.wanted("otter");
        let (send_stop, stop) = bounded(1);

        let result = thread::scope(|scope| {
            let creation = scope.spawn(|| create(&shop, &wanted, &stop));
            wait_for(&started);
            drop(send_stop);
            creation.join().unwrap()
        });

        assert_eq!(result, Err(WorktreeProblem::Stopped));
        assert_nothing_is_left(&shop, "otter");
    }

    #[test]
    fn stopping_keeps_a_branch_that_was_there_before() {
        let shop = SampleRepository::new();
        shop.git(&["branch", "fix-scroll"]);
        let (send_stop, stop) = bounded(1);
        drop(send_stop);
        shop.write_hook("exec sleep 60");

        let result = create(&shop, &shop.wanted("fix-scroll"), &stop);

        assert_eq!(result, Err(WorktreeProblem::Stopped));
        assert!(shop.has_branch("fix-scroll"));
        assert!(!shop.worktree_folder("fix-scroll").exists());
    }
}
