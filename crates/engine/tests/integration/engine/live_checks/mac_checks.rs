use super::checks::{INTERRUPTED, expect_answer, start};
use super::commands::{ALIAS, ALIAS_ANSWER, Commands, EXPORTED_VALUE, EXPORTED_VARIABLE};
use omegaterm_engine::contract::activity::ExitStatus;

use crate::engine::pane_tester::PaneTester;

pub fn runs_an_alias(commands: &Commands) {
    expect_answer(commands, ALIAS, ALIAS_ANSWER);
}

pub fn pauses_and_brings_back(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    tester.enter("bash -c 'echo begun; exec sleep 20'");
    tester.wait_for_output("\nbegun\n");
    tester.press_control('z');
    tester.wait_for_command_line();

    tester.enter("fg");
    tester.wait_until("the command is back", PaneTester::is_program_in_front);
    tester.press_control('c');
    tester.wait_for_command_line();
    assert_eq!(
        tester.finished_commands().last().unwrap().exit_status,
        INTERRUPTED
    );
}

pub fn works_with_strict_shell_options(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    for option in ["set -u", "set -e"] {
        tester.run(option);
        tester.run("echo still works");
        assert!(tester.output().ends_with("\nstill works\n"), "{option}");
    }
}

pub fn keeps_what_the_last_command_left_behind(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    tester.run("false | true | (exit 3)");
    tester.run("echo $? ${PIPESTATUS[@]}");
    assert!(tester.output().ends_with("\n3 1 0 3\n"));
    tester.run("echo left behind");
    tester.run("echo $_");
    assert!(tester.output().ends_with("\nbehind\n"));
}

pub fn leaves_the_persons_debug_trap_alone(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    tester.run("trap 'echo mine' DEBUG");
    tester.run("echo still works");
    assert!(tester.output().contains("\nmine\nstill works\n"));
    tester.run("trap -p DEBUG");
    assert!(tester.output().contains("trap -- 'echo mine' DEBUG"));
}

pub fn runs_two_commands_as_one(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    tester.run("echo one\n(echo two; exit 4)");
    let output = tester.output();
    for answer in ["one", "two"] {
        assert!(output.lines().any(|row| row == answer), "{output}");
    }
    tester.run("echo three");
    let finished = tester.finished_commands();
    assert_eq!(finished.len(), 2);
    assert_eq!(finished[0].exit_status, ExitStatus(4));
}

pub fn knows_names_and_variables(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    tester.ask_text(ALIAS);
    tester.wait_until("the alias is a known command", |tester| {
        tester.has_command_line_colour(ALIAS, "fish_color_command")
    });
    let names = tester.pane_file("names.fish");
    let is_passed_on = names.contains(&format!("set -gx {EXPORTED_VARIABLE} '{EXPORTED_VALUE}'"));
    assert!(is_passed_on);
}
