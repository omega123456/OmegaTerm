use super::checks::{INTERRUPTED, expect_answer, start};
use super::commands::{ALIAS, ALIAS_ANSWER, Commands, EXPORTED_VALUE, EXPORTED_VARIABLE};
use crate::engine::pane_tester::PaneTester;

pub fn runs_an_alias(commands: &Commands) {
    expect_answer(commands, ALIAS, ALIAS_ANSWER);
}

pub fn pauses_and_brings_back(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    tester.enter(commands.wait);
    tester.wait_until("the command is in front", PaneTester::is_program_in_front);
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
