use std::process::Command;

use omegaterm_engine::contract::activity::{ExitStatus, PaneActivity};
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::shells::{PaneLaunch, ShellId};
use omegaterm_engine::contract::snapshot::PaneSize;

use super::checks::{start, start_with};
use super::checks_elsewhere::private_folder_of;
use super::commands::{LINUX, first_distribution};
use super::live_checks;
use crate::engine::pane_tester::{PaneTester, Plan, usual_settings};

const LINUX_ONLY_FOLDER: &str = "/usr/lib";

live_checks! {
    checks, LINUX =>
    runs_a_new_alias,
    keeps_quotes_and_comments,
    runs_several_lines,
    runs_a_here_document,
    reports_the_exit_status,
    reports_an_unknown_command,
    prints_accents_and_japanese,
    runs_a_very_long_line,
    stops_with_control_c,
    stops_visible_output_after_50_ms,
    stops_visible_output_after_400_ms,
    stops_visible_output_after_1500_ms,
    stops_hidden_output_after_50_ms,
    stops_hidden_output_after_400_ms,
    stops_hidden_output_after_1500_ms,
    answers_a_question,
    continues_an_unfinished_command,
    shows_output_before_the_ready_message,
    keeps_text_when_resized_to_60_columns_and_back,
    keeps_keys_typed_while_resized,
}

live_checks! {
    checks_elsewhere, LINUX =>
    knows_aliases_and_programs,
    completes_files_programs_and_git_commands,
    follows_folder_project_and_branch,
    ignores_a_faked_message,
}

#[test]
fn returns_an_editable_prompt_after_each_empty_enter() {
    let Some(tester) = start_with(Plan::for_shell((LINUX.shell)())) else {
        return;
    };
    tester.press_enter_and_wait_for_the_next_prompt();
    tester.press_enter_and_wait_for_the_next_prompt();
    assert!(tester.finished_commands().is_empty());

    let finished = tester.run("echo hello");
    assert_eq!(finished.exit_status, ExitStatus::SUCCESS);
    assert_eq!(tester.finished_commands().len(), 1);
    assert_eq!(
        tester
            .output()
            .lines()
            .filter(|line| *line == "hello")
            .count(),
        1
    );
}

#[test]
fn returns_an_editable_prompt_after_space_and_enter() {
    let Some(tester) = start_with(Plan::for_shell((LINUX.shell)())) else {
        return;
    };
    tester.type_text(" ");
    tester.press_enter_and_wait_for_the_next_prompt();
    assert!(tester.finished_commands().is_empty());
}

#[test]
fn returns_an_editable_prompt_after_the_noop_command() {
    let Some(tester) = start_with(Plan::for_shell((LINUX.shell)())) else {
        return;
    };
    tester.type_text(":");
    tester.press_enter_and_wait_for_the_next_prompt();
    let commands = tester.finished_commands();
    assert_eq!(commands.len(), 1);
    assert_eq!(commands[0].text.as_deref(), Some(":"));
    assert_eq!(commands[0].exit_status, ExitStatus::SUCCESS);
}

#[test]
fn shows_its_own_prompt() {
    let mut settings = usual_settings();
    settings.general.shell_prompt = true;
    let plan = Plan {
        settings,
        ..Plan::for_shell((LINUX.shell)())
    };
    let Some(tester) = start_with(plan) else {
        return;
    };
    tester.run("PS1='mine> '");
    tester.run("true");
    let command_line = tester.command_line();
    let first_words: String = command_line.chars().take(6).collect();
    println!("remark: the prompt begins with {first_words:?}");
    assert!(command_line.starts_with("mine>"), "{command_line}");
}

fn open_second_pane(tester: &PaneTester, folder: &str) -> PaneId {
    let pane = PaneId::unique();
    tester.engine.request(Request::OpenPane {
        launch: PaneLaunch {
            pane,
            shell: (LINUX.shell)(),
            folder: folder.into(),
            first_command: None,
            resumed_agent: None,
            is_agent_wanted_now: false,
        },
        size: PaneSize::default(),
    });
    pane
}

fn shown_folder_of(tester: &PaneTester, wanted: PaneId) -> Option<String> {
    let events = tester.events().into_iter().rev();
    let mut folders = events.filter_map(|event| match event {
        Event::Pane {
            pane,
            event: PaneEvent::ShownFolderChanged(folder),
        } if pane == wanted => folder,
        _ => None,
    });
    folders.next().map(|folder| folder.to_string())
}

#[test]
fn opens_in_its_linux_folder_or_else_at_home() {
    let Some(tester) = start(&LINUX) else {
        return;
    };
    for (folder, expected) in [
        (LINUX_ONLY_FOLDER, LINUX_ONLY_FOLDER),
        ("/gone/for/good", "~"),
    ] {
        let pane = open_second_pane(&tester, folder);
        tester.wait_until(&format!("a pane opens in {expected}"), |tester| {
            shown_folder_of(tester, pane).as_deref() == Some(expected)
        });
    }
}

fn exists_in_linux(folder: &str) -> bool {
    let ShellId::Wsl(distribution) = (LINUX.shell)() else {
        return false;
    };
    let program = first_distribution().unwrap().program;
    let mut question = Command::new(program);
    question.args([
        "--distribution",
        &distribution,
        "--exec",
        "test",
        "-e",
        folder,
    ]);
    question.status().unwrap().success()
}

#[test]
fn leaves_no_folder_behind_after_exit() {
    let Some(tester) = start(&LINUX) else {
        return;
    };
    let folder = private_folder_of(&tester);
    assert!(exists_in_linux(&folder));
    tester.enter("exit");
    tester.wait_until("the folder is gone", |_| !exists_in_linux(&folder));
}

#[test]
fn leaves_no_folder_behind_after_the_pane_was_closed() {
    let Some(tester) = start(&LINUX) else {
        return;
    };
    let folder = private_folder_of(&tester);
    tester.enter("sleep 20");
    tester.wait_until("the command runs", |tester| tester.activity().is_running());
    tester.engine.request(Request::ClosePane(tester.pane));
    tester.wait_until("the folder is gone", |_| !exists_in_linux(&folder));
}

#[test]
fn takes_what_was_typed_during_the_start() {
    let plan = Plan::for_shell((LINUX.shell)());
    if first_distribution().is_none() {
        println!("left out: no Linux distribution is installed");
        return;
    }
    let tester = PaneTester::start(plan);
    tester.enter("echo typed early");
    tester.wait_until("the command has run once", |tester| {
        let output = tester.output();
        output.lines().filter(|row| *row == "typed early").count() == 1
    });
    tester.wait_for_command_line();
    assert_eq!(tester.activity(), PaneActivity::WaitingForCommand);
}
