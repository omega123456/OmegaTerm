use omegaterm_engine::contract::worktrees::{
    RepositoryPlace, StartingPoint, WorktreeEntry, WorktreeOverview,
};
use omegaterm_engine::worktrees::name_check::{NameCheck, NewFolder};

fn worktree(branch: &str, is_main: bool) -> WorktreeEntry {
    WorktreeEntry {
        folder: format!("/copies/{branch}").into(),
        branch: Some(branch.into()),
        is_main,
        lock: None,
        is_folder_missing: false,
    }
}

fn texts(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).into()).collect()
}

fn overview() -> WorktreeOverview {
    WorktreeOverview {
        place: RepositoryPlace {
            project: "shop".into(),
            main_folder: "/code/shop".into(),
            folder: "/code/shop".into(),
            worktree: None,
        },
        start: StartingPoint {
            name: "main".into(),
            commit: "0123456".into(),
            changed_files: Some(0),
        },
        worktrees: vec![worktree("main", true), worktree("worktree-alerts", false)],
        local_branches: texts(&[
            "main",
            "worktree-alerts",
            "fix-scroll",
            "Feature",
            "area/one",
        ]),
        remote_branches: texts(&["main", "windows-arm"]),
        new_folders_in: "/worktrees/shop".into(),
        taken_folder_names: texts(&["taken"]),
        suggested_name: "quiet-otter".into(),
    }
}

fn check(name: &str) -> NameCheck {
    NameCheck::of(name, &overview())
}

fn new_folder(name: &str) -> NewFolder {
    NewFolder {
        folder: format!("/worktrees/shop/{name}").into(),
        is_beside_a_taken_one: false,
    }
}

#[test]
fn a_free_name_makes_a_new_branch() {
    assert_eq!(
        check(" quiet-otter "),
        NameCheck::NewBranch(new_folder("quiet-otter"))
    );
    assert_eq!(check("feat/x"), NameCheck::NewBranch(new_folder("feat-x")));
}

#[test]
fn a_branch_that_exists_is_used() {
    assert_eq!(
        check("fix-scroll"),
        NameCheck::ExistingBranch(new_folder("fix-scroll"))
    );
}

#[test]
fn a_branch_with_a_worktree_leads_to_it() {
    let alerts = NameCheck::ExistingWorktree(worktree("worktree-alerts", false));
    assert_eq!(check("worktree-alerts"), alerts);
    assert_eq!(check("alerts"), alerts);
    assert_eq!(check("main"), NameCheck::MainCheckout);
}

#[test]
fn a_real_branch_comes_before_a_shortened_name() {
    let mut overview = overview();
    overview.local_branches.push("alerts".into());
    assert_eq!(
        NameCheck::of("alerts", &overview),
        NameCheck::ExistingBranch(new_folder("alerts"))
    );
}

#[test]
fn a_branch_that_was_never_fetched_here_is_refused() {
    assert_eq!(check("windows-arm"), NameCheck::OnlyOnARemote);
}

#[test]
fn a_name_too_close_to_a_branch_is_refused() {
    assert_eq!(
        check("feature"),
        NameCheck::DiffersInCapitals("Feature".into())
    );
    assert_eq!(
        check("feature/more"),
        NameCheck::BesideABranch("Feature".into())
    );
    assert_eq!(check("area"), NameCheck::BesideABranch("area/one".into()));
    assert_eq!(check("areas"), NameCheck::NewBranch(new_folder("areas")));
}

#[test]
fn a_taken_folder_is_never_used() {
    let beside = NewFolder {
        folder: "/worktrees/shop/taken-2".into(),
        is_beside_a_taken_one: true,
    };
    assert_eq!(check("taken"), NameCheck::NewBranch(beside));
}

#[test]
fn a_name_that_git_refuses_is_refused_at_once() {
    assert_eq!(check(""), NameCheck::Empty);
    assert_eq!(check("  "), NameCheck::Empty);
    let refused = [
        "a..b",
        "two words",
        "-option",
        "/start",
        "end/",
        "a//b",
        ".hidden",
        "a/.hidden",
        "end.",
        "file.lock",
        "a~1",
        "a^",
        "a:b",
        "a?",
        "a*",
        "a[b",
        "a\\b",
        "HEAD",
        "@",
        "a@{1}",
        "a\tb",
    ];
    for name in refused {
        assert_eq!(check(name), NameCheck::Invalid, "{name:?}");
    }
}

#[test]
fn a_name_of_a_windows_device_is_refused_only_there() {
    let is_refused = check("con") == NameCheck::Invalid;
    assert_eq!(is_refused, cfg!(windows));
}
