use std::fs;

use omegaterm_engine::contract::activity::{ExitStatus, PaneActivity};
use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::shells::{Platform, ShellId};
use omegaterm_engine::shells::catalogue::PlacesToLook;

use super::pane_tester::{PaneTester, Plan};

pub fn is_fish_missing() -> bool {
    let shells = PlacesToLook::on_this_computer().shells(Platform::Mac);
    let is_installed = shells.iter().any(|shell| shell.id == ShellId::Fish);
    if !is_installed {
        println!("left out: fish is not installed");
    }
    !is_installed
}

fn waiting_fish() -> Option<PaneTester> {
    if is_fish_missing() {
        return None;
    }
    let tester = PaneTester::start(Plan {
        prepare_home: |home| {
            let folder = home.join(".config/fish");
            fs::create_dir_all(&folder).unwrap();
            fs::write(
                folder.join("config.fish"),
                "function fish_prompt; echo 'own> '; end\nset -g fish_greeting\n",
            )
            .unwrap();
        },
        ..Plan::for_shell(ShellId::Fish)
    });
    tester.wait_for_output("own>");
    Some(tester)
}

#[test]
fn fish_runs_with_the_persons_own_setup() {
    let Some(tester) = waiting_fish() else { return };
    assert!(tester.snapshot().command_line.is_none());
    tester.enter("cd /usr; echo done here");
    tester.wait_until("the command has finished", |tester| {
        !tester.finished_commands().is_empty()
    });
    let finished = tester.finished_commands().remove(0);
    assert_eq!(finished.exit_status, ExitStatus::SUCCESS);
    let has_moved = tester
        .pane_events()
        .contains(&PaneEvent::FolderChanged("/usr".into()));
    assert!(has_moved);
}

#[test]
fn fish_counts_as_running_while_its_command_runs() {
    let Some(tester) = waiting_fish() else { return };
    tester.enter("sleep 20");
    tester.wait_until("the command is in front", PaneTester::is_program_in_front);
    assert!(tester.facts().command.running_since.is_some());
    tester.press_control('c');
    tester.wait_until("fish waits again", |tester| {
        tester.activity() == PaneActivity::WaitingForCommand
    });
}

#[test]
fn leaving_fish_closes_the_pane() {
    let Some(tester) = waiting_fish() else { return };
    tester.press_control('d');
    tester.wait_until("the pane is closed", |tester| {
        tester.pane_events().contains(&PaneEvent::Closed)
    });
}
