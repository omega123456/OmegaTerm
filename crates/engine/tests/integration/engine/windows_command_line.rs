use std::fs;

use omegaterm_engine::command_line::session::PaneInput;
use omegaterm_engine::contract::activity::PaneActivity;
use omegaterm_engine::contract::input::{Modifiers, NamedKey};
use omegaterm_engine::contract::requests::PaneRequest;
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::shells::power_shell::{
    LinkMessage, PowerShellCompletion, PowerShellCompletions, PowerShellNames,
};

use super::pane_tester::{PaneTester, named};
use super::stand_in;

const STAND_IN_FOR_CMD: &str = r#"#!/bin/bash
secret=${PROMPT#*;}
secret=${secret%%;*}
printf 'Stand-in for cmd\n'
while printf '\n%s>\033]9278;%s;prompt;%s\007' "$PWD" "$secret" "$PWD" && IFS= read -r line; do
    case $line in
        cls) printf '\033[H\033[2J' ;;
        'cd /d '*) eval "cd ${line#cd /d }" ;;
        *) eval "$line" ;;
    esac
done
"#;

fn waiting_pane() -> PaneTester {
    let tester = stand_in::start_program(ShellId::Cmd, STAND_IN_FOR_CMD);
    tester.wait_for_command_line();
    tester
}

fn wait_for_typed(tester: &PaneTester, text: &str) {
    tester.wait_until(&format!("{text:?} is typed"), |tester| {
        tester.command_line().contains(text)
    });
}

fn pane_with_open_list() -> PaneTester {
    let tester = waiting_pane();
    for file in ["listed-one", "listed-two"] {
        fs::write(tester.home.join(file), "").unwrap();
    }
    tester.ask_text("cat li");
    tester.press_tab_until_completed("listed-one");
    wait_for_typed(&tester, "cat listed-");
    tester
}

#[test]
fn the_shells_own_prompt_line_is_hidden_while_typing() {
    let tester = waiting_pane();
    assert_eq!(tester.output(), "Stand-in for cmd\n\n");
    tester.run("echo hello");
    let home = tester.home.display();
    let expected = format!("Stand-in for cmd\n\n{home}>echo hello\nhello\n\n");
    assert_eq!(
        tester.output().replace('\n', ""),
        expected.replace('\n', "")
    );
}

#[test]
fn commands_on_several_lines_run_one_after_another() {
    let tester = waiting_pane();
    let finished = tester.run("echo one\necho two");
    assert!(tester.output().contains("\none\n"));
    assert!(tester.output().contains("\ntwo\n"));
    assert_eq!(finished.text.as_deref(), Some("echo one\necho two"));
}

#[test]
fn an_open_block_gets_another_line_without_reaching_the_shell() {
    let tester = waiting_pane();
    tester.enter("for %n in (1) do (");
    tester.wait_until("a line is added", |tester| {
        let cursor = tester
            .snapshot()
            .command_line
            .as_ref()
            .and_then(|line| line.cursor);
        cursor.is_some_and(|cursor| cursor.visible_row == 2)
    });
    assert!(tester.finished_commands().is_empty());
}

#[test]
fn clearing_the_screen_runs_unseen() {
    let tester = waiting_pane();
    tester.run("echo hello");
    tester.press_control('l');
    tester.wait_until("the screen is empty", |tester| {
        tester.output().trim().is_empty() && !tester.command_line().is_empty()
    });
    assert_eq!(tester.finished_commands().len(), 1);
    assert_eq!(tester.activity(), PaneActivity::WaitingForCommand);
}

#[test]
fn a_faked_prompt_at_the_command_line_is_ignored() {
    let tester = waiting_pane();
    tester.run("(sleep 0.05; printf \"\\033]9278;$secret;prompt;/usr\\007late\") &");
    tester.wait_for_output("late");
    assert!(tester.command_line().starts_with('~'));
    tester.run("printf \"\\033]9278;$secret;prompt;/missing\\007\"");
    assert!(tester.command_line().starts_with('~'));
}

#[test]
fn moving_in_the_list_changes_the_typed_text() {
    let tester = pane_with_open_list();
    assert_eq!(tester.completions().shared_prefix, "listed-");
    tester.press_named(NamedKey::Down);
    wait_for_typed(&tester, "cat listed-one");
    tester.press_named(NamedKey::Tab);
    wait_for_typed(&tester, "cat listed-two");
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    tester.press(named(NamedKey::Tab, shift));
    wait_for_typed(&tester, "cat listed-one");

    tester.press_named(NamedKey::Enter);
    tester.wait_until("the list is closed", |tester| {
        tester.completions().entries.is_empty()
    });
    assert!(tester.command_line().contains("cat listed-one"));
    assert!(tester.finished_commands().is_empty());
}

#[test]
fn escape_and_typing_close_the_list() {
    let tester = pane_with_open_list();
    tester.press_named(NamedKey::Down);
    wait_for_typed(&tester, "cat listed-one");
    tester.press_named(NamedKey::Escape);
    tester.wait_until("the choice is undone", |tester| {
        let is_closed = tester.completions().entries.is_empty();
        is_closed && tester.command_line_cursor_column() == Some("cat listed-".len())
    });

    tester.press_tab_until_completed("listed-one");
    tester.type_text("t");
    tester.wait_until("the list is closed by typing", |tester| {
        let is_closed = tester.completions().entries.is_empty();
        is_closed && tester.command_line_cursor_column() == Some("cat listed-t".len())
    });
}

#[test]
fn a_click_accepts_an_entry() {
    let tester = pane_with_open_list();
    tester.ask(PaneRequest::ChooseCompletion(1));
    wait_for_typed(&tester, "cat listed-two");
    tester.wait_until("the list is closed", |tester| {
        tester.completions().entries.is_empty()
    });
}

#[test]
fn power_shells_answers_open_the_same_list() {
    let tester = waiting_pane();
    tester.ask_text("xyz");
    wait_for_typed(&tester, "xyz");
    tester.press_named(NamedKey::Tab);
    let item = |text: &str| PowerShellCompletion {
        text: text.into(),
        tip: Some("a tip".into()),
    };
    let answer = PowerShellCompletions {
        number: 1,
        start: 0,
        length: 3,
        items: vec![item("xyz-one"), item("xyz-two")],
    };
    tester.wait_until("the list is open", |tester| {
        tester.tell_session(PaneInput::Link(LinkMessage::Completions(answer.clone())));
        tester.completions().entries.len() == 2
    });
    let entry = tester.completions().entries.remove(0);
    assert_eq!(entry.description.as_deref(), Some("a tip"));
}

#[test]
fn power_shells_names_colour_its_commands() {
    let tester = waiting_pane();
    tester.tell_session(PaneInput::Link(LinkMessage::Names(PowerShellNames {
        commands: vec!["Get-Something".into()],
        ..PowerShellNames::default()
    })));
    tester.ask_text("Get-Something");
    tester.wait_until("the command is known", |tester| {
        tester.has_command_line_colour("Get-Something", "fish_color_command")
    });
    tester.tell_session(PaneInput::Link(LinkMessage::Unfinished));
    tester.wait_until_quiet();
    assert!(tester.command_line().contains("Get-Something"));
}
