use std::fs;
use std::time::{Duration, Instant};

use omegaterm_engine::command_line::session::PaneInput;
use omegaterm_engine::command_line::session::levels::{Answer, LevelAnswer, LevelNumber};
use omegaterm_engine::contract::activity::PaneActivity;
use omegaterm_engine::contract::input::{Modifiers, NamedKey};
use omegaterm_engine::contract::requests::PaneRequest;
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::shells::power_shell::{
    LinkMessage, PowerShellCompletion, PowerShellCompletions,
};
use omegaterm_engine::shells::program_environment::environment_of;
use omegaterm_engine::shells::windows_names::WindowsNames;

use super::pane_tester::{PaneTester, named};
use super::ssh_stand_in::{self, Server};
use super::stand_in::{self, StandIn};

const COMMANDS_OF_POWER_SHELL: usize = 3000;
const FOLDERS_IN_A_LONG_PATH: usize = 5000;
const LONGEST_TIME_TO_LEARN_NAMES: Duration = Duration::from_millis(1000);

const STAND_IN_FOR_CMD: &str = r#"#!/bin/bash
secret=${PROMPT#*;}
secret=${secret%%;*}
printf 'Stand-in for cmd\n'
trap : INT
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

fn tell_first_level(tester: &PaneTester, answer: Answer) {
    tester.tell_session(PaneInput::Answer(LevelAnswer {
        level: LevelNumber::FIRST,
        answer,
    }));
}

fn report_names(tester: &PaneTester, names: WindowsNames) {
    tester.wait_until("cmd's own names are known", |tester| {
        tester.pane_file("names.fish").contains("'assoc'")
    });
    tell_first_level(tester, Answer::Link(LinkMessage::Names(names)));
}

fn wait_until_known(tester: &PaneTester, command: &str) {
    tester.ask_text(command);
    tester.wait_until(&format!("{command} is known"), |tester| {
        tester.has_command_line_colour(command, "fish_color_command")
    });
}

fn columns_of(text: &str) -> usize {
    text.chars().count()
}

fn pane_with_open_list() -> PaneTester {
    let tester = waiting_pane();
    for file in ["listed-one", "listed-two"] {
        fs::write(tester.home.join(file), "").unwrap();
    }
    tester.ask_text("cat li");
    tester.press_tab_until_completed("listed-one");
    tester.wait_for_typed("cat listed-");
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
fn control_c_waits_until_the_shell_has_begun_the_command() {
    let tester = waiting_pane();
    tester.enter("sleep 5; read -r answer; echo got $answer");
    tester.wait_until("the command runs", |tester| tester.activity().is_running());
    let pressed = Instant::now();
    tester.press_control('c');
    tester.enter("next");
    tester.wait_for_output("got next");
    assert!(pressed.elapsed() > Duration::from_millis(100));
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
fn a_program_in_cmd_can_not_type_a_command() {
    let tester = waiting_pane();
    tester.run("printf \"\\033]9278;$secret;typed;touch%%20attacked%%0A\\007\"");
    tester.run("echo next");
    let output = tester.output();
    assert!(output.contains("\nnext\n"), "{output}");
    assert!(!tester.home.join("attacked").exists(), "{output}");
}

#[test]
fn a_program_in_cmd_can_not_announce_a_server() {
    let tester = waiting_pane();
    let number = "0".repeat(32);
    let server_secret = "1".repeat(32);
    let messages = [
        format!("$secret;connecting;{number};web9;web9;22;me"),
        format!("{number};there;{server_secret};bash;me;/home/me"),
    ];
    let faked = messages.map(|message| format!("\\033]9278;{message}\\007"));
    tester.enter(&format!("printf \"{}after\\n\"", faked.concat()));
    tester.wait_for_output("\nafter\n");
    assert_eq!(ssh_stand_in::latest_server(&tester), None);
    tester.run("echo next");
    assert!(tester.output().contains("\nnext\n"));
}

#[test]
fn moving_in_the_list_changes_the_typed_text() {
    let tester = pane_with_open_list();
    assert_eq!(tester.completions().shared_prefix, "listed-");
    tester.press_named(NamedKey::Down);
    tester.wait_for_typed("cat listed-one");
    tester.press_named(NamedKey::Tab);
    tester.wait_for_typed("cat listed-two");
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    tester.press(named(NamedKey::Tab, shift));
    tester.wait_for_typed("cat listed-one");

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
    tester.wait_for_typed("cat listed-one");
    tester.press_named(NamedKey::Escape);
    tester.wait_until("the choice is undone", |tester| {
        let is_closed = tester.completions().entries.is_empty();
        is_closed && tester.command_line_cursor_column() == Some(columns_of("❯ cat listed-"))
    });

    tester.press_tab_until_completed("listed-one");
    tester.type_text("t");
    tester.wait_until("the list is closed by typing", |tester| {
        let is_closed = tester.completions().entries.is_empty();
        is_closed && tester.command_line_cursor_column() == Some(columns_of("❯ cat listed-t"))
    });
}

#[test]
fn a_click_accepts_an_entry() {
    let tester = pane_with_open_list();
    tester.ask(PaneRequest::ChooseCompletion(1));
    tester.wait_for_typed("cat listed-two");
    tester.wait_until("the list is closed", |tester| {
        tester.completions().entries.is_empty()
    });
}

#[test]
fn power_shells_answers_open_the_same_list() {
    let tester = waiting_pane();
    tester.ask_text("xyz");
    tester.wait_for_typed("xyz");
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
        tell_first_level(
            tester,
            Answer::Link(LinkMessage::Completions(answer.clone())),
        );
        tester.completions().entries.len() == 2
    });
    let entry = tester.completions().entries.remove(0);
    assert_eq!(entry.description.as_deref(), Some("a tip"));
}

#[test]
fn power_shells_names_colour_its_commands() {
    let tester = waiting_pane();
    tell_first_level(
        &tester,
        Answer::Link(LinkMessage::Names(WindowsNames {
            commands: vec!["Get-Something".into()],
            ..WindowsNames::default()
        })),
    );
    tester.wait_until("the names are passed on", |tester| {
        tester.pane_file("names.fish").contains("Get-Something")
    });
    tester.ask_text("Get-Something");
    tester.wait_until("the command is known", |tester| {
        tester.has_command_line_colour("Get-Something", "fish_color_command")
    });
    tell_first_level(&tester, Answer::Link(LinkMessage::Unfinished));
    tester.wait_until_quiet();
    assert!(tester.command_line().contains("Get-Something"));
}

#[test]
fn many_names_and_a_long_path_do_not_hold_up_typing() {
    let tester = waiting_pane();
    let commands = (0..COMMANDS_OF_POWER_SHELL).map(|number| format!("Get-Thing{number}"));
    let folders: Vec<String> = (0..FOLDERS_IN_A_LONG_PATH)
        .map(|number| format!("/missing/folder{number}"))
        .collect();
    tell_first_level(
        &tester,
        Answer::Link(LinkMessage::Names(WindowsNames {
            commands: commands.collect(),
            variables: [("PATH".into(), folders.join(";"))].into(),
        })),
    );
    tester.wait_until("the names are passed on", |tester| {
        tester.pane_file("names.fish").contains("Get-Thing")
    });
    let passed_on = Instant::now();
    tester.ask_text("Get-Thing7");
    tester.wait_until("the command is known", |tester| {
        tester.has_command_line_colour("Get-Thing7", "fish_color_command")
    });
    let time_to_learn = passed_on.elapsed();
    println!("the names were known after {time_to_learn:?}");
    assert!(time_to_learn < LONGEST_TIME_TO_LEARN_NAMES);
}

#[test]
fn programs_in_the_panes_own_path_are_known_and_offered() {
    let tester = waiting_pane();
    let tools = tester.home.join("tools");
    fs::create_dir(&tools).unwrap();
    fs::write(tools.join("own-tool.cmd"), "").unwrap();
    let mut variables = environment_of(None);
    variables.insert("PATH".into(), tools.to_string_lossy().into_owned());
    report_names(
        &tester,
        WindowsNames {
            variables,
            ..WindowsNames::default()
        },
    );

    wait_until_known(&tester, "own-tool");
    tester.press_control('u');
    tester.ask_text("own-t");
    tester.press_tab_until_completed("own-tool");
}

#[test]
fn commands_of_modules_that_are_not_loaded_become_known_later() {
    let tester = waiting_pane();
    tester.ask_text("Compress-Things");
    tester.wait_until("the command is unknown", |tester| {
        tester.has_command_line_colour("Compress-Things", "fish_color_error")
    });
    report_names(
        &tester,
        WindowsNames {
            commands: vec!["Get-Loaded".into()],
            ..WindowsNames::default()
        },
    );
    tell_first_level(
        &tester,
        Answer::ModuleCommands(vec!["Compress-Things".into()]),
    );

    tester.wait_until("the typed command is known", |tester| {
        tester.has_command_line_colour("Compress-Things", "fish_color_command")
    });
    tester.wait_until("the typed text is as before", |tester| {
        tester.command_line_cursor_column() == Some(columns_of("❯ Compress-Things"))
    });
    tester.press_control('u');
    wait_until_known(&tester, "Get-Loaded");
}

#[test]
fn an_alias_made_at_the_command_line_of_cmd_is_known() {
    let tester = waiting_pane();
    tester.run("doskey greet=echo hello");

    wait_until_known(&tester, "greet");
}

#[test]
fn ssh_typed_in_cmd_stays_a_plain_terminal() {
    let tester = stand_in::start(StandIn {
        prepare_home: |home| {
            ssh_stand_in::install(home);
            ssh_stand_in::add_server(home, &Server::with_shell("web1", "/bin/bash"));
        },
        ..StandIn::of(ShellId::Cmd, STAND_IN_FOR_CMD)
    });
    let programs = tester.home.join("programs");
    tester.run(&format!("PATH={}:$PATH", programs.display()));
    tester.enter("ssh web1");
    tester.wait_until("the server is reached", |tester| {
        ssh_stand_in::connections(tester) == ["web1 plainly"]
    });
    tester.enter("exit");
    tester.wait_for_command_line();
    assert_eq!(ssh_stand_in::latest_server(&tester), None);
}
