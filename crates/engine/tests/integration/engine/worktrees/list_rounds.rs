use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use crossbeam_channel::{Receiver, unbounded};
use omegaterm_engine::contract::events::{Event, EventReceiver};
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::worktrees::{
    CheckedWorktree, RepositoryPlace, WorktreeEntry, WorktreeEvent, WorktreeListRound,
    WorktreeProblem, WorktreeRequest, WorktreeState,
};
use omegaterm_engine::engine::{Engine, EngineSetup};
use omegaterm_engine::folders::{BundledFolders, PersonalFolders};
use omegaterm_engine::worktrees::folder::real_folder;
use tempfile::TempDir;

use crate::real_repository::{change_first_file_and_keep_its_size, create_repository, git};

const WAIT_FOR_EVENT: Duration = Duration::from_secs(2);
const FIRST_ROUND: WorktreeListRound = WorktreeListRound(1);
const BRANCH: &str = "otter";
const FILTER_MARK: &str = "filter-was-started";

fn start(home: &Path, send_event: EventReceiver) -> Engine {
    Engine::start(EngineSetup {
        folders: PersonalFolders::in_home(home),
        bundled: BundledFolders::of_current_program().unwrap(),
        settings: Settings::default(),
        send_event,
    })
    .unwrap()
}

struct ListReader {
    engine: Engine,
    events: Receiver<Event>,
}

impl ListReader {
    fn start(home: &Path) -> Self {
        let (send, events) = unbounded();
        let engine = start(
            home,
            Arc::new(move |event| {
                send.send(event).unwrap();
            }),
        );
        Self { engine, events }
    }
}

fn project(home: &Path, name: &str) -> RepositoryPlace {
    let folder = real_folder(home).join(name);
    create_repository(&folder);
    RepositoryPlace {
        project: name.into(),
        main_folder: folder.clone(),
        folder,
        worktree: None,
    }
}

fn add_worktree(place: &RepositoryPlace, branch: &str) -> PathBuf {
    let folder = place
        .main_folder
        .with_file_name(format!("{}-{branch}", place.project));
    git(
        &place.main_folder,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            branch,
            &folder.to_string_lossy(),
        ],
    );
    folder
}

fn event_from(events: &Receiver<Event>) -> Event {
    events.recv_timeout(WAIT_FOR_EVENT).expect("engine event")
}

fn tagged_answers(events: &Receiver<Event>, count: usize) -> Vec<WorktreeEvent> {
    (0..count)
        .map(|_| match event_from(events) {
            Event::WorktreeListAnswer {
                round: FIRST_ROUND,
                answer,
            } => answer,
            other => panic!("expected an answer for the tagged round, got {other:?}"),
        })
        .collect()
}

fn plain_answers(events: &Receiver<Event>, count: usize) -> Vec<WorktreeEvent> {
    (0..count)
        .map(|_| match event_from(events) {
            Event::Worktrees(answer) => answer,
            other => panic!("expected an ordinary worktree answer, got {other:?}"),
        })
        .collect()
}

fn assert_list_precedes_check(
    answers: &[WorktreeEvent],
    place: &RepositoryPlace,
    folder: &Path,
) -> WorktreeEntry {
    let mut remaining = answers.iter();
    let listed = remaining
        .find_map(|answer| match answer {
            WorktreeEvent::ListRead {
                place: listed_place,
                worktrees,
            } if listed_place == place => Some(worktrees),
            _ => None,
        })
        .expect("project list");
    let worktree = listed
        .iter()
        .find(|worktree| worktree.folder == folder)
        .expect("listed worktree");
    assert!(remaining.any(|answer| matches!(
        answer,
        WorktreeEvent::Checked(CheckedWorktree { worktree: checked, state: WorktreeState::Checked(_) })
            if checked == worktree
    )));
    worktree.clone()
}

#[test]
fn two_projects_send_tagged_lists_before_their_checks_and_a_fresh_check_is_untagged() {
    let home = TempDir::new().unwrap();
    let shop = project(home.path(), "shop");
    let site = project(home.path(), "site");
    let shop_worktree = add_worktree(&shop, BRANCH);
    let site_worktree = add_worktree(&site, BRANCH);
    let ListReader { engine, events } = ListReader::start(home.path());

    engine.request(Request::Worktrees(WorktreeRequest::ReadListsFor {
        round: FIRST_ROUND,
        places: vec![shop.clone(), site.clone()],
    }));

    let answers = tagged_answers(&events, 4);
    let worktree = assert_list_precedes_check(&answers, &shop, &shop_worktree);
    assert_list_precedes_check(&answers, &site, &site_worktree);

    engine.request(Request::Worktrees(WorktreeRequest::Check {
        main_folder: shop.main_folder,
        worktree: worktree.clone(),
    }));

    assert!(matches!(
        event_from(&events),
        Event::Worktrees(WorktreeEvent::Checked(CheckedWorktree {
            worktree: checked,
            state: WorktreeState::Checked(_),
        })) if checked == worktree
    ));
}

#[test]
fn retry_uses_the_same_round_and_reads_the_project_again() {
    let home = TempDir::new().unwrap();
    let shop = project(home.path(), "shop");
    git(
        &shop.main_folder,
        &["config", "filter.marking.clean", "cat"],
    );
    let ListReader { engine, events } = ListReader::start(home.path());
    engine.request(Request::Worktrees(WorktreeRequest::ReadListsFor {
        round: FIRST_ROUND,
        places: vec![shop.clone()],
    }));
    assert_eq!(
        tagged_answers(&events, 1),
        [WorktreeEvent::ListNotRead {
            place: shop.clone(),
            problem: WorktreeProblem::Refused
        }]
    );

    git(
        &shop.main_folder,
        &["config", "--unset", "filter.marking.clean"],
    );
    let folder = add_worktree(&shop, BRANCH);
    engine.request(Request::Worktrees(WorktreeRequest::RetryListFor {
        round: FIRST_ROUND,
        place: shop.clone(),
    }));

    assert_list_precedes_check(&tagged_answers(&events, 2), &shop, &folder);
}

fn refuse_linked_status(folder: &Path) {
    let filter = format!("echo started > {FILTER_MARK}; cat");
    git(
        folder,
        &["config", "--worktree", "filter.marking.clean", &filter],
    );
    fs::write(folder.join(".gitattributes"), "first-file filter=marking\n").unwrap();
    change_first_file_and_keep_its_size(folder);
}

#[test]
fn a_refused_project_and_a_refused_linked_worktree_do_not_stop_other_checks() {
    let home = TempDir::new().unwrap();
    let shop = project(home.path(), "shop");
    git(
        &shop.main_folder,
        &["config", "filter.marking.clean", "cat"],
    );
    let site = project(home.path(), "site");
    git(
        &site.main_folder,
        &["config", "extensions.worktreeConfig", "true"],
    );
    let clean = add_worktree(&site, BRANCH);
    let refused = add_worktree(&site, "refused");
    refuse_linked_status(&refused);
    let ListReader { engine, events } = ListReader::start(home.path());

    engine.request(Request::Worktrees(WorktreeRequest::ReadLists(vec![
        shop.clone(),
        site.clone(),
    ])));

    let answers = plain_answers(&events, 4);
    assert!(answers.contains(&WorktreeEvent::ListNotRead {
        place: shop,
        problem: WorktreeProblem::Refused,
    }));
    assert_list_precedes_check(&answers, &site, &clean);
    assert!(answers.iter().any(|answer| matches!(
        answer,
        WorktreeEvent::Checked(CheckedWorktree { worktree, state: WorktreeState::Unknown })
            if worktree.folder == refused
    )));
    assert!(!refused.join(FILTER_MARK).exists());

    git(&refused, &["status", "--porcelain"]);
    assert!(refused.join(FILTER_MARK).exists());
}
