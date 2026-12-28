use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::shells::{Platform, ShellId};
use omegaterm_engine::contract::worktrees::{WorktreeEvent, WorktreeProblem, WorktreeRequest};
use omegaterm_engine::shells::catalogue::PlacesToLook;

use super::{answer, latest_place, wanted, worktree_folder};
use crate::engine::pane_tester::{PaneTester, Plan};
use crate::real_repository::create_repository;
use crate::running_programs::is_running;

const AT_ONCE: Duration = Duration::from_secs(2);
const ASKED_FISH: &str = "asked-fish";
const CONFIG_THAT_HANGS_WHEN_FISH_IS_ASKED: &str = "function fish_prompt; echo 'own> '; end
set -g fish_greeting
if not status is-interactive
    echo $fish_pid > $HOME/new
    mv $HOME/new $HOME/asked-fish
    sleep 20
end
";

fn is_fish_installed() -> bool {
    let shells = PlacesToLook::on_this_computer().shells(Platform::Mac);
    shells.iter().any(|shell| shell.id == ShellId::Fish)
}

fn prepare_home(home: &Path) {
    let settings = home.join(".config/fish");
    fs::create_dir_all(&settings).unwrap();
    fs::write(
        settings.join("config.fish"),
        CONFIG_THAT_HANGS_WHEN_FISH_IS_ASKED,
    )
    .unwrap();
    create_repository(&home.join("shop"));
}

fn creation_that_waits_for_fish() -> Option<PaneTester> {
    if !is_fish_installed() {
        println!("left out: fish is not installed");
        return None;
    }
    let tester = PaneTester::start(Plan {
        prepare_home,
        ..Plan::for_shell(ShellId::Fish)
    });
    tester.wait_for_output("own>");
    tester.enter("cd shop");
    tester.wait_until("the pane is in the repository", |tester| {
        latest_place(tester).is_some()
    });
    let request = WorktreeRequest::Create(wanted(&tester));
    tester.engine.request(Request::Worktrees(request));
    tester.wait_until("fish is asked", |tester| {
        tester.home.join(ASKED_FISH).exists()
    });
    Some(tester)
}

fn asked_fish(tester: &PaneTester) -> String {
    let program = fs::read_to_string(tester.home.join(ASKED_FISH)).unwrap();
    program.trim().into()
}

#[test]
fn closing_the_engine_does_not_wait_for_a_fish_that_hangs() {
    let Some(tester) = creation_that_waits_for_fish() else {
        return;
    };
    let fish = asked_fish(&tester);
    let PaneTester { engine, _files, .. } = tester;

    let closing = Instant::now();
    drop(engine);

    assert!(closing.elapsed() < AT_ONCE);
    assert!(!is_running(&fish));
}

#[test]
fn stopping_a_creation_also_stops_a_fish_that_hangs() {
    let Some(tester) = creation_that_waits_for_fish() else {
        return;
    };
    let fish = asked_fish(&tester);
    let stopping = Instant::now();

    let event = answer(&tester, WorktreeRequest::StopCreating);

    assert!(stopping.elapsed() < AT_ONCE);
    let problem = WorktreeProblem::Stopped;
    let wanted = wanted(&tester);
    assert_eq!(event, WorktreeEvent::NotCreated { wanted, problem });
    assert!(!worktree_folder(&tester).exists());
    assert!(!is_running(&fish));
}
