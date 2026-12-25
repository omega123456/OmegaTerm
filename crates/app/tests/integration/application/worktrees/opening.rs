use std::fs;
use std::path::Path;

use gpui::TestAppContext;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::shells::{PaneLaunch, Platform, ShellId};
use omegaterm_engine::contract::worktrees::{RepositoryPlace, WorktreeOverview};
use omegaterm_engine::worktrees::folder::real_folder;
use tempfile::TempDir;

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

use super::support::{
    answer_with, choose_in_new_tab_menu, choose_in_tab_menu, finish_creation, main_checkout,
    overview, repository_event, window_in_a_repository, window_with,
};

fn latest_launch(window: &WindowTester<'_>) -> PaneLaunch {
    let requests = window.requests.all().into_iter().rev();
    requests
        .filter_map(|request| match request {
            Request::OpenPane { launch, .. } => Some(launch),
            _ => None,
        })
        .next()
        .unwrap()
}

fn overview_of(folder: &Path) -> WorktreeOverview {
    WorktreeOverview {
        place: RepositoryPlace {
            main_folder: folder.into(),
            folder: folder.into(),
            ..main_checkout()
        },
        ..overview()
    }
}

struct Folders {
    _files: TempDir,
    repository: std::path::PathBuf,
    worktree: std::path::PathBuf,
}

impl Folders {
    fn new() -> Self {
        let files = TempDir::new().unwrap();
        let home = real_folder(files.path());
        let repository = home.join("omegaTerm");
        let worktree = home.join("quiet-otter");
        fs::create_dir_all(repository.join("crates")).unwrap();
        fs::create_dir_all(repository.join("only-here")).unwrap();
        fs::create_dir_all(worktree.join("crates")).unwrap();
        Self {
            _files: files,
            repository,
            worktree,
        }
    }

    fn enter(&self, window: &mut WindowTester<'_>, inside: &str) {
        let pane = window.focused_pane();
        let place = overview_of(&self.repository).place;
        window.receive(repository_event(pane, place));
        window.receive(Event::Pane {
            pane,
            event: PaneEvent::FolderChanged(self.repository.join(inside)),
        });
    }

    fn make(&self, window: &mut WindowTester<'_>) {
        answer_with(window, overview_of(&self.repository));
        window.press("enter");
        finish_creation(window, self.worktree.clone());
    }
}

#[gpui::test]
fn a_tab_starts_the_default_shell_in_the_group_of_the_pane(cx: &mut TestAppContext) {
    let folders = Folders::new();
    let mut window = window_in_a_repository(cx);
    window.change(|application, cx| application.open_tab(&ShellId::Bash, cx));
    let tab = window.shown_tab().id;
    window.change(|application, cx| {
        application.change_with(|workspace| workspace.with_tab_in_new_group(tab), cx);
    });
    folders.enter(&mut window, "crates");

    choose_in_new_tab_menu(&mut window, "New worktree");
    folders.make(&mut window);

    let launch = latest_launch(&window);
    assert_eq!(launch.shell, ShellId::Zsh);
    assert_eq!(launch.folder, folders.worktree);
    assert_eq!(launch.first_command, None);
    let group = window.workspace().tab(tab).unwrap().group;
    assert!(group.is_some());
    assert_eq!(window.shown_tab().group, group);
}

#[gpui::test]
fn a_split_copies_the_shell_and_the_place_of_its_pane(cx: &mut TestAppContext) {
    let folders = Folders::new();
    let mut window = window_in_a_repository(cx);
    window.change(|application, cx| application.open_tab(&ShellId::Bash, cx));
    folders.enter(&mut window, "crates");

    choose_in_tab_menu(&mut window, "Split right in a new worktree");
    folders.make(&mut window);

    let launch = latest_launch(&window);
    assert_eq!(launch.shell, ShellId::Bash);
    assert_eq!(launch.folder, folders.worktree.join("crates"));
    assert_eq!(window.shown_tab().splits.pane_ids()[1], launch.pane);
    assert_eq!(window.focused_pane(), launch.pane);
}

#[gpui::test]
fn a_split_starts_at_the_top_when_its_place_is_missing_there(cx: &mut TestAppContext) {
    let folders = Folders::new();
    let mut window = window_in_a_repository(cx);
    folders.enter(&mut window, "only-here");

    choose_in_tab_menu(&mut window, "Split down in a new worktree");
    folders.make(&mut window);

    assert_eq!(latest_launch(&window).folder, folders.worktree);
}

#[gpui::test]
fn a_split_whose_pane_is_gone_becomes_a_tab(cx: &mut TestAppContext) {
    let folders = Folders::new();
    let mut window = window_in_a_repository(cx);
    window.change(|application, cx| application.open_default_tab(cx));
    let pane = window.focused_pane();
    folders.enter(&mut window, "crates");
    choose_in_tab_menu(&mut window, "Split right in a new worktree");
    answer_with(&mut window, overview_of(&folders.repository));
    window.press("enter");

    window.receive(Event::Pane {
        pane,
        event: PaneEvent::Closed,
    });
    finish_creation(&mut window, folders.worktree.clone());

    assert_eq!(window.workspace().layout().tabs.len(), 2);
    assert!(!window.shown_tab().splits.has_several_panes());
    assert_eq!(latest_launch(&window).folder, folders.worktree);
}

#[gpui::test]
fn a_worktree_that_exists_opens_at_once(cx: &mut TestAppContext) {
    let folders = Folders::new();
    let mut window = window_in_a_repository(cx);
    folders.enter(&mut window, "crates");
    choose_in_new_tab_menu(&mut window, "New worktree");
    let mut known = overview_of(&folders.repository);
    known.worktrees[1].folder.clone_from(&folders.worktree);
    answer_with(&mut window, known);

    super::support::type_name(&mut window, "command-alerts");
    window.press("enter");

    assert_eq!(latest_launch(&window).folder, folders.worktree);
    assert_eq!(super::support::wanted_worktree(&window), None);
}

#[gpui::test]
fn a_default_shell_in_linux_gives_way_to_the_shell_of_the_pane(cx: &mut TestAppContext) {
    let folders = Folders::new();
    let mut setup = SampleSetup {
        platform: Platform::Windows,
        ..SampleSetup::default()
    };
    setup.settings.general.shell_windows = ShellId::Wsl("Ubuntu".into());
    let mut window = window_with(setup, cx);
    window.change(|application, cx| application.open_tab(&ShellId::Cmd, cx));
    folders.enter(&mut window, "crates");

    choose_in_new_tab_menu(&mut window, "New worktree");
    folders.make(&mut window);

    assert_eq!(latest_launch(&window).shell, ShellId::Cmd);
}
