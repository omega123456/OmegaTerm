use omegaterm_engine::contract::activity::ExitStatus;

use super::checks::{is_on_a_server, start};
use super::checks_elsewhere::private_folder_of;
use super::commands::{Place, SERVER};
use super::live_checks;
use super::passage::NEVER_ASK;
use crate::engine::pane_tester::PaneTester;

live_checks! {
    checks, SERVER =>
    runs_a_new_alias,
    keeps_quotes_and_comments,
    runs_several_lines,
    runs_a_here_document,
    reports_the_exit_status,
    reports_an_unknown_command,
    prints_accents_and_japanese,
    runs_a_very_long_line,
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
    checks_elsewhere, SERVER =>
    knows_aliases_and_programs,
    completes_files_programs_and_git_commands,
    follows_folder_project_and_branch,
    ignores_a_faked_message,
}

fn ssh_command() -> String {
    let Place::Server(server) = (SERVER.place)() else {
        return String::new();
    };
    format!("ssh {} {server}", NEVER_ASK.join(" "))
}

fn leave_with(tester: &PaneTester, command: &str) {
    tester.enter(command);
    tester.wait_until("the pane is back on this computer", |tester| {
        !tester.finished_commands().is_empty() && !is_on_a_server(tester)
    });
    tester.wait_for_command_line();
}

#[test]
fn comes_back_with_the_exit_status() {
    let Some(tester) = start(&SERVER) else {
        return;
    };
    let finished_there = tester.finished_commands().len();
    leave_with(&tester, "exit 3");
    let finished = tester.finished_commands();
    assert_eq!(finished[finished_there].exit_status, ExitStatus(3));
    assert!(!tester.output().contains("omegaterm-"));
    tester.run("echo here again");
    assert!(tester.output().contains("\nhere again\n"));
}

#[test]
fn leaves_no_folder_behind_after_exit() {
    let Some(tester) = start(&SERVER) else {
        return;
    };
    let folder = private_folder_of(&tester);
    leave_with(&tester, "exit");
    tester.enter(&ssh_command());
    tester.wait_until("the server is reached again", is_on_a_server);
    let looked = tester.run(&format!("test -e {folder}"));
    assert_eq!(looked.exit_status, ExitStatus(1));
}

#[test]
fn leaves_a_command_for_the_server_untouched() {
    let Some(tester) = start(&SERVER) else {
        return;
    };
    leave_with(&tester, "exit");
    let finished = tester.run(&format!("{} 'echo far; exit 5'", ssh_command()));
    assert_eq!(finished.exit_status, ExitStatus(5));
    assert!(tester.output().contains("\nfar\n"));
    assert!(!is_on_a_server(&tester));
}

#[test]
fn takes_what_was_typed_during_the_login() {
    let Some(tester) = start(&SERVER) else {
        return;
    };
    leave_with(&tester, "exit");
    tester.enter(&ssh_command());
    tester.wait_until("ssh runs", |tester| tester.activity().is_running());
    tester.enter("echo typed early");
    tester.wait_until("the command has run once", |tester| {
        let output = tester.output();
        output.lines().filter(|row| *row == "typed early").count() == 1
    });
    tester.wait_until("the server is reached", is_on_a_server);
}
