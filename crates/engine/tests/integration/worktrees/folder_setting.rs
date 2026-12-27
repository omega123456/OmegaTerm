use std::path::{Path, PathBuf};

use omegaterm_engine::contract::worktrees::WorktreeFolder;
use omegaterm_engine::worktrees::folder::{WorktreePlaces, folder_name_of, free_name};

fn setting(text: &str) -> Option<WorktreeFolder> {
    WorktreeFolder::try_from(text.to_owned()).ok()
}

fn home() -> PathBuf {
    std::env::temp_dir().join("home")
}

fn folder_for(text: &str, main_folder: &Path) -> PathBuf {
    WorktreePlaces {
        setting: &setting(text).unwrap(),
        main_folder,
        home: &home(),
    }
    .folder()
}

#[test]
fn a_folder_can_start_at_home_anywhere_or_in_the_repository() {
    let shop = home().join("code").join("shop");
    let anywhere = std::env::temp_dir().join("copies");
    let anywhere_text = anywhere.to_string_lossy().into_owned();

    let usual = WorktreeFolder::default();
    assert_eq!(
        folder_for(usual.as_str(), &shop),
        home().join(".worktrees").join("shop")
    );
    assert_eq!(folder_for("~", &shop), home());
    assert_eq!(folder_for(&anywhere_text, &shop), anywhere);
    assert_eq!(
        folder_for(".claude/worktrees", &shop),
        shop.join(".claude").join("worktrees")
    );
    assert_eq!(
        folder_for("~/$project-copies", &shop),
        home().join("shop-copies")
    );
}

#[test]
fn a_repository_without_files_gives_its_name_without_the_ending() {
    let bare = home().join("shop.git");
    let usual = WorktreeFolder::default();
    assert_eq!(
        folder_for(usual.as_str(), &bare),
        home().join(".worktrees").join("shop")
    );
}

#[test]
fn a_folder_that_leads_nowhere_is_refused() {
    let refused = [
        "",
        " ",
        " ~/worktrees",
        "~/worktrees\n",
        "~robin/worktrees",
        "~/worktrees/$branch",
        "../worktrees",
        "~/worktrees/../other",
        ".",
        ".git/worktrees",
    ];
    for text in refused {
        assert_eq!(setting(text), None, "{text:?}");
    }
}

#[cfg(windows)]
#[test]
fn a_windows_folder_needs_its_drive() {
    assert!(setting(r"D:\worktrees\$project").is_some());
    assert!(setting(r"~\worktrees\$project").is_some());
    assert_eq!(setting(r"\worktrees"), None);
    assert_eq!(setting("D:worktrees"), None);
}

#[test]
fn a_branch_gives_a_folder_name_that_both_systems_accept() {
    let names = [
        ("quiet-otter", "quiet-otter"),
        ("feature/check\"out", "feature-check-out"),
        ("con", "con-branch"),
        ("LPT1.fix", "LPT1.fix-branch"),
        ("console", "console"),
        ("com10", "com10"),
    ];
    for (branch, folder) in names {
        assert_eq!(folder_name_of(branch), folder);
    }
}

#[test]
fn a_long_branch_gives_a_short_folder_name() {
    let branch = "a".repeat(39) + "/" + &"b".repeat(100);
    assert_eq!(folder_name_of(&branch), "a".repeat(39));
}

#[test]
fn a_taken_folder_name_gets_the_next_free_number() {
    let taken = ["Otter".to_owned(), "otter-2".to_owned()];
    assert_eq!(free_name("otter".into(), &taken), "otter-3");
    assert_eq!(free_name("heron".into(), &taken), "heron");
}
