use std::fs;
use std::process::Command;

use omegaterm_engine::contract::activity::{ExitStatus, PaneActivity};
use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::shells::{Platform, ShellId};
use omegaterm_engine::contract::snapshot::PaneSize;
use omegaterm_engine::shells::catalogue::PlacesToLook;

use super::pane_tester::{PaneTester, Plan};

const USUAL_ROWS: u16 = 30;
const ROWS_FOR_A_WHOLE_TRACE: u16 = 500;
const START_FILE: &str = "function fish_prompt; echo 'own> '; end
set -g fish_greeting
env > from-the-start-file
";

const SLOW_START_FILE_WITH_A_QUESTION: &str = "set -g fish_greeting
echo starting
sleep 0.4
read --prompt-str 'Update now? ' answer
echo $answer > answer
";

pub fn is_fish_missing() -> bool {
    let shells = PlacesToLook::on_this_computer().shells(Platform::Mac);
    let is_installed = shells.iter().any(|shell| shell.id == ShellId::Fish);
    if !is_installed {
        println!("left out: fish is not installed");
    }
    !is_installed
}

fn waiting_fish() -> Option<PaneTester> {
    waiting_fish_with_rows(USUAL_ROWS)
}

fn waiting_fish_with_rows(rows: u16) -> Option<PaneTester> {
    if is_fish_missing() {
        return None;
    }
    let tester = PaneTester::start(Plan {
        prepare_home: |home| {
            let folder = home.join(".config/fish");
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("config.fish"), START_FILE).unwrap();
        },
        size: PaneSize { columns: 100, rows },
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

fn typed_command(tester: &PaneTester) -> Option<String> {
    tester.facts().command.text
}

fn wait_until_shown_as_running(tester: &PaneTester, text: &str) {
    tester.wait_until(&format!("{text:?} is shown as running"), |tester| {
        matches!(tester.activity(), PaneActivity::Running(command)
            if command.text.as_deref() == Some(text))
    });
}

#[test]
fn printed_text_never_replaces_the_command_that_the_person_typed() {
    let Some(tester) = waiting_fish() else { return };
    let command = r"printf '\e]9278;wrong;command;planted\a\e]9278;wrong;command-ended\a\e]133;C;cmdline_url=planted\a'; read answer";
    tester.enter(command);
    wait_until_shown_as_running(&tester, "planted");
    assert_eq!(typed_command(&tester).as_deref(), Some(command));
}

#[test]
fn printed_marks_of_a_new_prompt_and_command_only_make_the_typed_command_forgotten() {
    let Some(tester) = waiting_fish() else { return };
    tester.enter(r"printf '\e]133;A\a\e]133;C;cmdline_url=planted\a'; read answer");
    wait_until_shown_as_running(&tester, "planted");
    assert_eq!(typed_command(&tester), None);
}

#[test]
fn text_that_is_printed_at_the_prompt_of_fish_does_not_count_as_typed() {
    let Some(tester) = waiting_fish() else { return };
    let pipe = tester.home.join("pipe");
    let made = Command::new("mkfifo").arg(&pipe).status().unwrap();
    assert!(made.success());
    tester.enter("cat pipe &");
    tester.wait_until("fish waits again", |tester| {
        !tester.finished_commands().is_empty()
    });
    fs::write(pipe, "\x1b]133;C;cmdline_url=planted\x07").unwrap();
    wait_until_shown_as_running(&tester, "planted");
    tester.wait_until("the ended command is forgotten", |tester| {
        typed_command(tester).is_none()
    });
}

#[test]
fn commands_of_a_shell_inside_fish_are_shown_but_do_not_count_as_typed_here() {
    let Some(tester) = waiting_fish() else { return };
    tester.enter("fish --no-config --init-command 'echo inside'");
    tester.wait_for_output("inside");
    tester.enter("read answer");
    wait_until_shown_as_running(&tester, "read answer");
    assert_eq!(typed_command(&tester), None);
}

#[test]
fn programs_of_fish_find_neither_the_secret_nor_its_folder() {
    let Some(tester) = waiting_fish() else { return };
    tester.enter("env > from-the-prompt; set --show > variables; echo written");
    tester.wait_for_output("\nwritten\n");
    let secret = tester.pane_file("secret");
    for file in ["from-the-start-file", "from-the-prompt"] {
        let environment = fs::read_to_string(tester.home.join(file)).unwrap();
        assert!(environment.contains("TERM_PROGRAM=omegaTerm"));
        assert!(!environment.contains("OMEGATERM_SECRET"));
        assert!(!environment.contains("OMEGATERM_FOLDER"));
        assert!(!environment.contains(secret.trim_end()));
    }
    let variables = fs::read_to_string(tester.home.join("variables")).unwrap();
    assert!(!variables.contains(secret.trim_end()));
    let start_file = fs::read_to_string(tester.home.join(".config/fish/config.fish")).unwrap();
    assert_eq!(start_file, START_FILE);
}

#[test]
fn tracing_the_commands_of_fish_shows_no_secret() {
    for trace in ["1", "all"] {
        let Some(tester) = waiting_fish_with_rows(ROWS_FOR_A_WHOLE_TRACE) else {
            return;
        };
        tester.enter(&format!("set fish_trace {trace}"));
        tester.enter("echo traced");
        tester.wait_for_output("\ntraced\n");
        let secret = tester.pane_file("secret");
        assert!(tester.output().contains("> echo traced"));
        assert!(
            !tester.output().contains(secret.trim_end()),
            "with fish_trace={trace}"
        );
    }
}

#[test]
fn a_missing_secret_file_disturbs_neither_the_output_nor_the_exit_status() {
    let Some(tester) = waiting_fish() else { return };
    fs::remove_file(tester.pane_path("secret")).unwrap();
    tester.enter("false | true | false");
    tester.enter("echo pipes $pipestatus");
    tester.wait_for_output("\npipes 1 0 1\n");
    tester.enter("false");
    tester.enter("echo status $status");
    tester.wait_for_output("\nstatus 1\n");
    assert!(!tester.output().contains("hooks.fish"));
    assert!(!tester.output().contains("warning"));
}

#[test]
fn the_first_command_waits_for_the_first_prompt_and_never_answers_a_question() {
    if is_fish_missing() {
        return;
    }
    let tester = PaneTester::start(Plan {
        prepare_home: |home| {
            let folder = home.join(".config/fish");
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("config.fish"), SLOW_START_FILE_WITH_A_QUESTION).unwrap();
        },
        first_command: Some("echo ran >> runs".into()),
        ..Plan::for_shell(ShellId::Fish)
    });
    tester.wait_for_output("Update now?");
    tester.enter("later");
    tester.wait_until("the question is answered", |tester| {
        tester.home.join("answer").exists()
    });
    tester.wait_until("the first command has finished", |tester| {
        !tester.finished_commands().is_empty()
    });
    let answer = fs::read_to_string(tester.home.join("answer")).unwrap();
    assert_eq!(answer, "later\n");
    let runs = fs::read_to_string(tester.home.join("runs")).unwrap();
    assert_eq!(runs, "ran\n");
}

#[test]
fn leaving_fish_closes_the_pane() {
    let Some(tester) = waiting_fish() else { return };
    tester.press_control('d');
    tester.wait_until("the pane is closed", |tester| {
        tester.pane_events().contains(&PaneEvent::Closed)
    });
}
