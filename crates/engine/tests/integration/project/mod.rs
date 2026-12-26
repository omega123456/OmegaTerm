use std::fs;
use std::path::Path;

use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::shells::{PaneLaunch, Platform, ShellId};
use omegaterm_engine::contract::worktrees::{RefusalReason, RefusedRepository};
use omegaterm_engine::project::{PlaceElsewhere, ProjectFacts, ReportedWorkingCopy};
use omegaterm_engine::worktrees::folder::real_folder;
use tempfile::TempDir;

use crate::real_repository::{create_repository, git};

const HOME: &str = "/people/someone";

fn project_without_reading(folder: &str) -> Option<String> {
    ProjectFacts::without_reading(Path::new(folder), Path::new(HOME)).project
}

fn project_elsewhere(folder: &str, working_copy: ReportedWorkingCopy) -> ProjectFacts {
    ProjectFacts::elsewhere(&PlaceElsewhere {
        folder: Path::new(folder),
        home: Path::new(HOME),
        working_copy,
    })
}

fn project_in_linux(folder: &str) -> Option<String> {
    project_elsewhere(folder, ReportedWorkingCopy::default()).project
}

fn project_at_start(shell: ShellId) -> Option<String> {
    let launch = PaneLaunch {
        pane: PaneId::unique(),
        shell,
        folder: "/work/shop".into(),
        first_command: None,
        resumed_agent: None,
        is_agent_wanted_now: false,
    };
    ProjectFacts::expected_at_start(&launch, Path::new(HOME)).project
}

fn write_repository(folder: &Path, branch: &str) {
    let repository = folder.join(".git");
    fs::create_dir_all(&repository).unwrap();
    fs::write(
        repository.join("HEAD"),
        format!("ref: refs/heads/{branch}\n"),
    )
    .unwrap();
}

#[test]
fn a_folder_inside_a_repository_belongs_to_the_folder_that_holds_it() {
    let files = TempDir::new().unwrap();
    let inner = files.path().join("omegaTerm/crates/app");
    fs::create_dir_all(&inner).unwrap();
    write_repository(&files.path().join("omegaTerm"), "main");

    let facts = ProjectFacts::read(&inner, Path::new(HOME));

    assert_eq!(facts.project.as_deref(), Some("omegaTerm"));
    assert_eq!(facts.branch.as_deref(), Some("main"));
}

#[test]
fn a_worktree_has_the_name_of_its_main_repository() {
    let files = TempDir::new().unwrap();
    let worktree = files.path().join("omegaTerm/worktrees/sharper-text");
    let its_repository = files.path().join("omegaTerm/.git/worktrees/sharper-text");
    fs::create_dir_all(&worktree).unwrap();
    fs::create_dir_all(&its_repository).unwrap();
    write_repository(&files.path().join("omegaTerm"), "main");
    fs::write(its_repository.join("HEAD"), "ref: refs/heads/sharp\n").unwrap();
    fs::write(its_repository.join("commondir"), "../..\n").unwrap();
    let pointer = format!("gitdir: {}\n", its_repository.display());
    fs::write(worktree.join(".git"), pointer).unwrap();

    let facts = ProjectFacts::read(&worktree, Path::new(HOME));

    assert_eq!(facts.project.as_deref(), Some("omegaTerm"));
    assert_eq!(facts.branch.as_deref(), Some("sharp"));
    let place = facts.place.unwrap();
    assert_eq!(place.project, "omegaTerm");
    assert_eq!(place.worktree.as_deref(), Some("sharp"));
    assert_eq!(place.folder, real_folder(&worktree));
    let main_folder = files.path().join("omegaTerm");
    assert_eq!(place.main_folder, real_folder(&main_folder));
}

#[test]
fn a_repository_without_worktrees_is_its_own_place() {
    let files = TempDir::new().unwrap();
    let folder = files.path().join("omegaTerm");
    fs::create_dir(&folder).unwrap();
    write_repository(&folder, "main");

    let place = ProjectFacts::read(&folder, Path::new(HOME)).place.unwrap();

    assert_eq!(place.worktree, None);
    assert_eq!(place.folder, place.main_folder);
}

#[test]
fn a_submodule_is_not_a_worktree() {
    let files = TempDir::new().unwrap();
    let main = files.path().join("omegaTerm");
    let submodule = main.join("themes");
    create_repository(&files.path().join("themes"));
    create_repository(&main);
    let original = files.path().join("themes");
    git(
        &main,
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "--quiet",
            "add",
            &original.to_string_lossy(),
            "themes",
        ],
    );

    let facts = ProjectFacts::read(&submodule, Path::new(HOME));

    assert_eq!(facts.project.as_deref(), Some("themes"));
    assert_eq!(facts.place.unwrap().worktree, None);
}

#[test]
fn a_shell_elsewhere_has_no_place_on_this_computer() {
    let shop = ReportedWorkingCopy {
        repository: Some("/people/someone/shop".into()),
        branch: Some("main".into()),
    };

    assert_eq!(project_elsewhere("/people/someone/shop", shop).place, None);
}

#[test]
fn a_folder_without_git_has_its_own_name_and_no_branch() {
    let files = TempDir::new().unwrap();
    let folder = files.path().join("notes");
    fs::create_dir(&folder).unwrap();

    let facts = ProjectFacts::read(&folder, Path::new(HOME));

    assert_eq!(facts.project.as_deref(), Some("notes"));
    assert_eq!(facts.branch, None);
}

#[test]
fn the_home_folder_is_a_tilde_also_when_it_holds_a_repository() {
    let files = TempDir::new().unwrap();
    write_repository(files.path(), "main");

    let facts = ProjectFacts::read(files.path(), files.path());

    assert_eq!(facts.project.as_deref(), Some("~"));
    assert_eq!(facts.branch.as_deref(), Some("main"));
    assert_eq!(project_without_reading(HOME).as_deref(), Some("~"));
}

#[test]
fn a_root_folder_shows_its_path() {
    assert_eq!(project_without_reading("/").as_deref(), Some("/"));
    assert_eq!(project_in_linux("/").as_deref(), Some("/"));
}

#[cfg(windows)]
#[test]
fn a_drive_shows_its_path() {
    assert_eq!(project_without_reading(r"C:\").as_deref(), Some(r"C:\"));
}

#[test]
fn a_linux_folder_has_its_own_name() {
    let project = project_in_linux("/home/someone/shop");
    assert_eq!(project.as_deref(), Some("shop"));
}

#[test]
fn a_shell_elsewhere_names_projects_by_the_same_rule() {
    let shop = ReportedWorkingCopy {
        repository: Some("/people/someone/shop".into()),
        branch: Some("main".into()),
    };
    let inside = project_elsewhere("/people/someone/shop/src", shop);
    assert_eq!(inside.project.as_deref(), Some("shop"));
    assert_eq!(inside.branch.as_deref(), Some("main"));

    let whole_home = ReportedWorkingCopy {
        repository: Some(HOME.into()),
        branch: Some("0123456".into()),
    };
    let at_home = project_elsewhere(HOME, whole_home);
    assert_eq!(at_home.project.as_deref(), Some("~"));
    assert_eq!(at_home.branch.as_deref(), Some("0123456"));
    assert_eq!(project_in_linux(HOME).as_deref(), Some("~"));
}

#[test]
fn control_characters_never_reach_a_name() {
    let project = project_without_reading("/work/two\nlines\u{1b}[31m");
    assert_eq!(project.as_deref(), Some("twolines[31m"));
}

#[test]
fn an_empty_folder_name_is_no_project() {
    assert_eq!(project_without_reading(""), None);
}

#[test]
fn only_a_shell_that_tells_its_folder_has_a_project_at_the_start() {
    for shell in [ShellId::Zsh, ShellId::Fish, ShellId::Cmd] {
        assert_eq!(project_at_start(shell).as_deref(), Some("shop"));
    }
    for shell in [ShellId::GitBash, ShellId::Wsl("Ubuntu".into())] {
        assert_eq!(project_at_start(shell), None);
    }
}

#[test]
fn a_folder_that_is_not_read_yet_keeps_the_project_it_is_inside_of() {
    let files = TempDir::new().unwrap();
    let project = files.path().join("omegaTerm");
    write_repository(&project, "main");
    let known = ProjectFacts::read(&project, Path::new(HOME));

    let inside = known.expected_in(&project.join("crates"), Path::new(HOME));
    let outside = known.expected_in(&files.path().join("notes"), Path::new(HOME));

    assert_eq!(inside, known);
    assert_eq!(outside.project.as_deref(), Some("notes"));
    assert_eq!(outside.branch, None);
}

#[test]
fn a_refused_repository_leaves_the_name_of_the_folder_and_says_why() {
    let files = TempDir::new().unwrap();
    let folder = files.path().join("notes");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join(".git"), "gitdir: \\\\host\\share\n").unwrap();

    let facts = ProjectFacts::read_on(&folder, Path::new(HOME), Platform::Windows);

    assert_eq!(facts.project.as_deref(), Some("notes"));
    assert_eq!(facts.branch, None);
    assert_eq!(facts.place, None);
    assert_eq!(facts.repository(), None);
    assert_eq!(
        facts.refusal,
        Some(RefusedRepository {
            folder,
            reason: RefusalReason::LeadsToAnotherComputer,
        })
    );
}
