mod list_rounds;
#[cfg(unix)]
mod slow_fish;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::worktrees::{
    BranchEnd, CheckedWorktree, CreatedWorktree, RefusalReason, RepositoryPlace, WantedRemoval,
    WantedWorktree, WorktreeEntry, WorktreeEvent, WorktreeOverview, WorktreeProblem,
    WorktreeRequest, WorktreeState,
};

use super::pane_tester::{PaneTester, Plan, default_shell};
use crate::real_repository::{change_first_file_and_keep_its_size, create_repository, git};

const NAME: &str = "quiet-otter";

fn pane_in_a_repository(prepare: fn(&Path)) -> PaneTester {
    let tester = PaneTester::start(Plan {
        prepare_home: prepare,
        ..Plan::for_shell(default_shell())
    });
    tester.run("cd shop");
    tester.wait_until("the pane is in the repository", |tester| {
        latest_place(tester).is_some()
    });
    tester
}

fn latest_place(tester: &PaneTester) -> Option<RepositoryPlace> {
    let events = tester.pane_events().into_iter().rev();
    events
        .filter_map(|event| match event {
            PaneEvent::RepositoryChanged(place) => Some(place),
            _ => None,
        })
        .next()
        .flatten()
}

fn worktree_events(tester: &PaneTester) -> Vec<WorktreeEvent> {
    let events = tester.events().into_iter();
    events
        .filter_map(|event| match event {
            Event::Worktrees(event) => Some(event),
            _ => None,
        })
        .collect()
}

fn answer(tester: &PaneTester, request: WorktreeRequest) -> WorktreeEvent {
    let answers_before = worktree_events(tester).len();
    tester.engine.request(Request::Worktrees(request));
    tester.wait_until("the engine has answered", |tester| {
        worktree_events(tester).len() > answers_before
    });
    worktree_events(tester).remove(answers_before)
}

fn overview(tester: &PaneTester) -> Arc<WorktreeOverview> {
    let place = latest_place(tester).unwrap();
    match answer(tester, WorktreeRequest::ReadOverview(place)) {
        WorktreeEvent::OverviewRead(overview) => overview,
        other => panic!("{other:?}"),
    }
}

fn wanted(tester: &PaneTester) -> WantedWorktree {
    WantedWorktree {
        pane: tester.pane,
        place: latest_place(tester).unwrap(),
        name: NAME.into(),
    }
}

fn created(tester: &PaneTester) -> CreatedWorktree {
    match answer(tester, WorktreeRequest::Create(wanted(tester))) {
        WorktreeEvent::Created { worktree, .. } => worktree,
        other => panic!("{other:?}"),
    }
}

fn worktree_folder(tester: &PaneTester) -> PathBuf {
    tester.home.join(".worktrees").join("shop").join(NAME)
}

#[test]
fn a_pane_can_get_a_worktree_and_knows_that_it_is_in_one() {
    let tester = pane_in_a_repository(|home| create_repository(&home.join("shop")));
    let overview = overview(&tester);
    assert_eq!(overview.start.name, "main");
    assert_eq!(
        overview.new_folders_in,
        worktree_folder(&tester).parent().unwrap()
    );

    let worktree = created(&tester);

    assert_eq!(worktree.folder, worktree_folder(&tester));
    tester.run(&format!("cd '{}'", worktree.folder.display()));
    tester.wait_until("the pane is in the worktree", |tester| {
        latest_place(tester).is_some_and(|place| place.worktree.as_deref() == Some(NAME))
    });
    let place = latest_place(&tester).unwrap();
    assert_eq!(place.project, "shop");
    assert_eq!(place.folder, worktree.folder);
    assert_eq!(place.main_folder, overview.place.main_folder);

    tester.run("cd ~");
    tester.wait_until("the pane has left the repository", |tester| {
        latest_place(tester).is_none()
    });
}

fn in_a_worktree(tester: &PaneTester) -> WorktreeEntry {
    let worktree = created(tester);
    tester.run(&format!("cd '{}'", worktree.folder.display()));
    let place = overview(tester).place.clone();
    let listed = answer(tester, WorktreeRequest::ReadList(place));
    let WorktreeEvent::ListRead { worktrees, .. } = listed else {
        panic!("{listed:?}");
    };
    assert_eq!(worktrees.len(), 2);
    assert!(worktrees[0].is_main);
    worktrees[1].clone()
}

fn clean_folders(tester: &PaneTester) -> Vec<PathBuf> {
    let events = worktree_events(tester).into_iter();
    events
        .filter_map(|event| match event {
            WorktreeEvent::Checked(CheckedWorktree {
                worktree,
                state: WorktreeState::Checked(_),
            }) => Some(worktree.folder),
            _ => None,
        })
        .collect()
}

#[test]
fn the_list_of_worktrees_is_followed_by_the_state_of_each() {
    let tester = pane_in_a_repository(|home| create_repository(&home.join("shop")));

    let worktree = in_a_worktree(&tester);

    tester.wait_until("the worktree is checked", |tester| {
        clean_folders(tester) == [worktree.folder.clone()]
    });
}

#[test]
fn a_worktree_goes_after_its_panes_have_ended() {
    let tester = pane_in_a_repository(|home| create_repository(&home.join("shop")));
    let worktree = in_a_worktree(&tester);
    tester.enter("sleep 60");
    tester.wait_until("a program is running", |tester| {
        tester.activity().is_running()
    });
    let main_folder = latest_place(&tester).unwrap().main_folder;
    let wanted = WantedRemoval {
        main_folder,
        worktree: worktree.clone(),
        panes: vec![tester.pane],
        is_forced: false,
        deletes_branch: true,
    };

    tester
        .engine
        .request(Request::Worktrees(WorktreeRequest::Remove(wanted.clone())));

    let branch = BranchEnd::Deleted;
    let removed = Event::Worktrees(WorktreeEvent::Removed { wanted, branch });
    tester.wait_until("the worktree is removed", |tester| {
        tester.events().contains(&removed)
    });
    let events = tester.pane_events();
    assert!(events.contains(&PaneEvent::Closed));
    assert!(!worktree.folder.exists());
}

#[test]
fn shutdown_waits_for_the_current_clean_removal() {
    let tester = pane_in_a_repository(|home| create_repository(&home.join("shop")));
    let place = latest_place(&tester).unwrap();
    let folder = created(&tester).folder;
    let wanted = WantedRemoval {
        main_folder: place.main_folder,
        worktree: WorktreeEntry {
            folder: folder.clone(),
            branch: Some(NAME.into()),
            is_main: false,
            lock: None,
            is_folder_missing: false,
        },
        panes: Vec::new(),
        is_forced: false,
        deletes_branch: false,
    };
    tester
        .engine
        .request(Request::Worktrees(WorktreeRequest::RemoveIfAllInMain(
            wanted.clone(),
        )));
    tester.engine.request(Request::StopAllPanes);
    tester.wait_until("the engine has stopped", |tester| {
        tester.events().contains(&Event::AllPanesStopped)
    });

    let removed = Event::Worktrees(WorktreeEvent::Removed {
        wanted,
        branch: BranchEnd::Kept,
    });
    let events = tester.events();
    let removal = events.iter().position(|event| *event == removed).unwrap();
    let stopped = events
        .iter()
        .position(|event| *event == Event::AllPanesStopped)
        .unwrap();
    assert!(removal < stopped);
    assert!(!folder.exists());
}

#[test]
fn a_repository_without_commits_answers_with_its_problem() {
    let tester = pane_in_a_repository(|home| {
        let shop = home.join("shop");
        std::fs::create_dir(&shop).unwrap();
        git(&shop, &["init", "--quiet"]);
    });
    let place = latest_place(&tester).unwrap();

    let event = answer(&tester, WorktreeRequest::ReadOverview(place.clone()));

    let problem = WorktreeProblem::NoCommits;
    assert_eq!(event, WorktreeEvent::OverviewNotRead { place, problem });
}

#[cfg(unix)]
mod hooks {
    use std::fs;

    use omegaterm_engine::contract::shells::ShellId;
    use omegaterm_engine::folders::PersonalFolders;
    use omegaterm_engine::logging;

    use super::super::privacy::text_of_files_in;
    use super::*;
    use crate::scripts_to_run::write_program;

    const MARK: &str = "hook-has-started";
    const HOOK: &str = "shop/.git/hooks/post-checkout";

    fn write_script(file: &Path, script: &str) {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        write_program(file, &format!("#!/bin/sh\n{script}\n"));
    }

    fn write_hook(home: &Path, script: &str) {
        let shop = home.join("shop");
        create_repository(&shop);
        write_script(&home.join(HOOK), script);
        let hooks = home.join(HOOK);
        let hooks = hooks.parent().unwrap().to_string_lossy();
        git(&shop, &["config", "core.hooksPath", &hooks]);
    }

    fn assert_that_a_hook_finds_a_program_of(shell: ShellId) {
        let tester = PaneTester::start(Plan {
            prepare_home: |home| {
                write_hook(home, "set-up-for-omegaterm");
                write_script(
                    &home.join("programs/set-up-for-omegaterm"),
                    "echo ready > set-up",
                );
            },
            ..Plan::for_shell(shell)
        });
        tester.run("cd shop; export PATH=\"$HOME/programs:$PATH\"");
        tester.wait_until("the pane is in the repository", |tester| {
            latest_place(tester).is_some()
        });

        let worktree = created(&tester);

        assert!(!worktree.has_hook_failed);
        assert!(worktree.folder.join("set-up").exists());
    }

    #[test]
    fn a_hook_finds_a_program_that_only_zsh_knows() {
        assert_that_a_hook_finds_a_program_of(ShellId::Zsh);
    }

    #[test]
    fn a_hook_finds_a_program_that_only_bash_knows() {
        assert_that_a_hook_finds_a_program_of(ShellId::Bash);
    }

    fn start_an_endless_creation() -> PaneTester {
        let tester = pane_in_a_repository(|home| {
            write_hook(home, &format!("touch {MARK}; exec sleep 60"));
        });
        let request = WorktreeRequest::Create(wanted(&tester));
        tester.engine.request(Request::Worktrees(request));
        tester.wait_until("the hook has started", |tester| {
            worktree_folder(tester).join(MARK).exists()
        });
        tester
    }

    #[test]
    fn a_creation_can_be_stopped() {
        let tester = start_an_endless_creation();

        let event = answer(&tester, WorktreeRequest::StopCreating);

        let problem = WorktreeProblem::Stopped;
        let wanted = wanted(&tester);
        assert_eq!(event, WorktreeEvent::NotCreated { wanted, problem });
        assert!(!worktree_folder(&tester).exists());
    }

    #[test]
    fn what_a_hook_prints_is_neither_shown_nor_logged() {
        let tester = pane_in_a_repository(|home| {
            write_hook(
                home,
                "echo planted-text-90210; echo planted-text-90210 >&2; exit 7",
            );
        });
        let folders = PersonalFolders::in_home(&tester.home);
        let running_log = logging::start(&folders).unwrap();

        let worktree = created(&tester);

        assert!(worktree.has_hook_failed);
        log::logger().flush();
        drop(running_log);
        assert!(!text_of_files_in(&folders.logs()).contains("planted-text"));
        assert!(!tester.output().contains("planted-text"));
    }

    #[test]
    fn quitting_stops_a_creation_and_clears_it_away() {
        let tester = start_an_endless_creation();

        tester.engine.request(Request::StopAllPanes);

        tester.wait_until("everything has stopped", |tester| {
            tester.events().contains(&Event::AllPanesStopped)
        });
        assert!(!worktree_folder(&tester).exists());
    }
}

fn repository_with_a_filter(home: &Path) {
    let repository = home.join("shop");
    let mark = home.join("filter-was-started");
    create_repository(&repository);
    let filter = format!("touch '{}'; cat", mark.display());
    git(&repository, &["config", "filter.marking.clean", &filter]);
    std::fs::write(repository.join(".gitattributes"), "* filter=marking\n").unwrap();
    change_first_file_and_keep_its_size(&repository);
}

fn is_told_of_a_program_in_the_settings(tester: &PaneTester) -> bool {
    tester.pane_events().iter().any(|event| {
        matches!(
            event,
            PaneEvent::RepositoryRefused(Some(refused))
                if refused.reason == RefusalReason::NamesAProgram
        )
    })
}

#[test]
fn a_pane_says_why_it_shows_no_changes_of_a_repository_that_names_a_program() {
    let tester = pane_in_a_repository(repository_with_a_filter);

    tester.wait_until(
        "the refusal has arrived",
        is_told_of_a_program_in_the_settings,
    );

    let mark = tester.home.join("filter-was-started");
    assert!(!mark.exists());
}
