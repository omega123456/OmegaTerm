use std::fs;

use omegaterm_engine::contract::activity::PaneActivity;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::input::{KeyboardLayout, Modifiers, NamedKey, Paste, PasteStyle};
use omegaterm_engine::contract::project_commands::{
    InsertProjectCommand, InsertRefusalReason, LaunchNotRunReason, LaunchProjectCommand,
    ProjectCommandsEvent, ProjectCommandsRequest,
};
use omegaterm_engine::contract::requests::{PaneRequest, Request};
use omegaterm_engine::contract::shells::{PaneLaunch, ShellId};
use omegaterm_engine::contract::snapshot::PaneSize;
use omegaterm_engine::folders::PersonalFolders;

use crate::read_only_file::ReadOnlyFile;

use super::pane_tester::{PaneTester, Plan, character_with, default_shell, named, waiting_pane};

const PRINTABLE_CHARACTERS_OF_LAYOUTS: [&str; 6] = [
    "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789",
    "`~!@#$%^&*()-_=+[]{}\\|;:'\",.<>/?£¬¦€",
    "äöüßÄÖÜ§°´²³µ",
    "éèçàùâêîôûëïüÉÈÇÀÙ¨¤",
    "áéíóöőúüűÁÉÍÓÖŐÚÜŰđĐłŁ×÷¸˝˛˙",
    "ąćęłńóśźżĄĆĘŁŃÓŚŹŻ",
];

#[test]
fn every_character_of_common_keyboards_arrives_unchanged() {
    let tester = waiting_pane();
    for characters in PRINTABLE_CHARACTERS_OF_LAYOUTS {
        tester.type_text("'");
        tester.type_text(characters);
        tester.wait_for_typed(characters);
        tester.press_control('u');
        tester.wait_until("the line is empty", |tester| {
            !tester.command_line().contains(characters)
        });
    }
}

#[test]
fn a_character_typed_with_control_and_alt_stays_text() {
    let tester = waiting_pane();
    let control_and_alt = Modifiers {
        control: true,
        alt: true,
        ..Modifiers::default()
    };
    tester.type_text("'a");
    tester.press(character_with('q', control_and_alt, Some("@")));
    tester.type_text("b");
    tester.wait_for_typed("'a@b");
}

#[test]
fn shift_and_alt_with_enter_add_a_line() {
    let tester = waiting_pane();
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    let alt = Modifiers {
        alt: true,
        ..Modifiers::default()
    };
    tester.ask_text("echo one");
    tester.press(named(NamedKey::Enter, shift));
    tester.ask_text("echo two");
    tester.press(named(NamedKey::Enter, alt));
    tester.ask_text("echo three");
    tester.wait_for_typed("❯ echo one\n  echo two\n  echo three\n");
    assert_eq!(tester.activity(), PaneActivity::WaitingForCommand);
    tester.press_named(NamedKey::Enter);
    tester.wait_for_output("one\ntwo\nthree\n");
}

#[test]
fn pasted_lines_wait_for_enter() {
    let tester = waiting_pane();
    tester.ask(PaneRequest::Paste(Paste {
        text: "echo pasted\r\necho \x1b[31mlines\n".into(),
        style: PasteStyle::KeepLines,
    }));
    tester.wait_for_typed("❯ echo pasted\n  echo [31mlines\n");
    assert!(tester.finished_commands().is_empty());
}

#[test]
fn commands_are_painted_with_the_roles_of_the_command_line() {
    let tester = waiting_pane();
    tester.ask_text("echo 'quoted'");
    tester.wait_until("the words have colours", |tester| {
        let has_command = tester.has_command_line_colour("echo", "fish_color_command");
        has_command && tester.has_command_line_colour("'quoted'", "fish_color_quote")
    });
    tester.press_named(NamedKey::Enter);
    tester.wait_for_output("\nquoted\n");
    assert!(tester.has_output_colour("echo", "fish_color_command"));
    assert!(tester.has_output_colour("'quoted'", "fish_color_quote"));
    assert!(tester.has_output_colour("~", "fish_color_cwd"));
}

#[test]
fn a_command_typed_as_soon_as_the_shell_is_ready_gets_its_colour() {
    let tester = PaneTester::start(Plan::for_shell(default_shell()));
    tester.wait_until("the shell is ready", |tester| {
        tester.activity() == PaneActivity::WaitingForCommand
    });
    tester.ask(PaneRequest::Resize(PaneSize {
        columns: 70,
        rows: 30,
    }));
    tester.type_text("echo");
    tester.wait_until("the command has its colour", |tester| {
        tester.has_command_line_colour("echo", "fish_color_command")
    });
}

#[test]
fn an_unknown_command_has_the_colour_for_mistakes() {
    let tester = waiting_pane();
    tester.ask_text("crago");
    tester.wait_until("the word is marked", |tester| {
        tester.has_command_line_colour("crago", "fish_color_error")
    });
}

#[test]
fn finished_commands_come_back_from_the_history() {
    let tester = waiting_pane();
    tester.run("echo remembered");
    tester.run(" echo private");
    tester.press_named(NamedKey::Up);
    tester.wait_for_typed("echo remembered");
    tester.press_control('c');
    tester.wait_until("the line is empty", |tester| {
        !tester.command_line().contains("remembered")
    });
    tester.ask_text("echo rem");
    tester.wait_until("the rest is suggested", |tester| {
        tester.has_command_line_colour("embered", "fish_color_autosuggestion")
    });
}

#[test]
fn the_history_search_fills_in_a_command() {
    let tester = waiting_pane();
    tester.run("echo needle");
    tester.run("echo other");
    tester.press_control('r');
    tester.wait_until("the search is open", |tester| {
        tester.command_line().contains("search:")
    });
    tester.ask_text("needle");
    tester.wait_until("the command is found", |tester| {
        !tester.command_line().contains("echo other")
    });
    tester.press_named(NamedKey::Enter);
    tester.wait_until("the command is filled in", |tester| {
        let text = tester.command_line();
        text.contains("echo needle") && !text.contains("search:")
    });
    assert_eq!(tester.finished_commands().len(), 2);
}

#[test]
fn the_first_command_runs_as_if_typed() {
    let tester = PaneTester::start(Plan {
        first_command: Some("echo 'typed for you'".into()),
        ..Plan::for_shell(default_shell())
    });
    tester.wait_for_output("echo 'typed for you'\ntyped for you\n");
    tester.wait_for_command_line();
    let finished = tester.finished_commands().remove(0);
    assert_eq!(finished.text.as_deref(), Some("echo 'typed for you'"));
}

#[test]
fn keys_pressed_while_the_shell_starts_are_kept() {
    let tester = PaneTester::start(Plan::for_shell(default_shell()));
    tester.enter("echo early");
    tester.wait_for_output("echo early\nearly\n");
}

#[test]
fn typing_goes_on_when_messages_for_the_command_line_cannot_be_written() {
    let tester = waiting_pane();
    let messages = PersonalFolders::in_home(&tester.home).pane_messages(tester.pane);
    let protected = ReadOnlyFile::protect(&messages.join("message"));
    tester.enter("echo first");
    tester.wait_for_output("echo first\nfirst\n");

    tester.enter("echo second");
    tester.wait_for_output("echo second\nsecond\n");

    drop(protected);
    tester.enter("echo third");
    tester.wait_for_output("echo third\nthird\n");
    tester.wait_for_command_line();
}

#[test]
fn clearing_the_screen_keeps_the_typed_text() {
    let tester = waiting_pane();
    tester.run("echo before");
    tester.ask_text("echo kept");
    tester.wait_for_typed("echo kept");
    tester.press_control('l');
    tester.wait_until("the output is gone", |tester| tester.output().is_empty());
    assert!(tester.command_line().contains("echo kept"));
}

#[test]
fn going_back_a_folder_moves_the_real_shell() {
    let tester = waiting_pane();
    fs::create_dir(tester.home.join("inner")).unwrap();
    tester.run("cd inner");
    assert!(tester.command_line().starts_with("~/inner") || cfg!(windows));
    tester.press(named(
        NamedKey::Left,
        Modifiers {
            alt: true,
            ..Modifiers::default()
        },
    ));
    tester.wait_until("the folder is home again", |tester| {
        tester.command_line().trim() == "~\n❯"
    });
    tester.run("pwd");
    let home = tester.home.display().to_string();
    assert!(tester.output().contains(&home), "{}", tester.output());
}

#[test]
fn the_branch_is_part_of_the_prompt() {
    let tester = PaneTester::start(Plan {
        prepare_home: |home| {
            let repository = home.join(".git");
            fs::create_dir(&repository).unwrap();
            fs::write(repository.join("HEAD"), "ref: refs/heads/feature/tabs\n").unwrap();
        },
        ..Plan::for_shell(default_shell())
    });
    tester.wait_for_command_line();
    assert!(tester.command_line().starts_with("~ feature/tabs"));
    assert!(tester.has_command_line_colour("feature/tabs", "magenta"));
    assert_eq!(tester.facts().place.branch.as_deref(), Some("feature/tabs"));
}

#[test]
fn own_bindings_from_input_fish_are_loaded() {
    let tester = PaneTester::start(Plan {
        prepare_home: |home| {
            fs::create_dir_all(home.join(".omegaterm")).unwrap();
            let bindings = "abbr --add greeting 'echo expanded'\n";
            fs::write(home.join(".omegaterm/input.fish"), bindings).unwrap();
        },
        ..Plan::for_shell(default_shell())
    });
    tester.wait_for_command_line();
    tester.enter("greeting");
    tester.wait_for_output("echo expanded\nexpanded\n");
}

#[test]
fn a_known_keyboard_makes_option_act_as_alt() {
    let tester = waiting_pane();
    tester
        .engine
        .request(Request::UseKeyboardLayout(KeyboardLayout {
            system_name: "com.apple.keylayout.US".into(),
        }));
    tester.ask_text("echo first second");
    tester.wait_for_typed("first second");
    let alt = Modifiers {
        alt: true,
        ..Modifiers::default()
    };
    let option_character = cfg!(unix).then_some("∫");
    tester.press(character_with('b', alt, option_character));
    tester.type_text("X");
    tester.wait_for_typed("first Xsecond");
}

fn request_insert(tester: &PaneTester, shell: ShellId, command: &str) {
    tester
        .engine
        .request(Request::ProjectCommands(ProjectCommandsRequest::Insert(
            InsertProjectCommand {
                pane: tester.pane,
                expected_shell: shell,
                expected_folder: tester.home.clone(),
                command: command.into(),
            },
        )));
}

fn wait_for_refusal(tester: &PaneTester, expected: InsertRefusalReason) {
    tester.wait_until("insert refusal arrives", |tester| {
        tester.events().iter().any(|event| {
            matches!(
                event,
                Event::ProjectCommands(ProjectCommandsEvent::InsertRefused { reason, .. })
                    if *reason == expected
            )
        })
    });
}

#[test]
fn project_command_insertion_edits_without_running_and_protects_drafts_and_folder() {
    let tester = waiting_pane();
    request_insert(&tester, default_shell(), "echo prepared ");
    tester.wait_for_typed("echo prepared");
    assert_eq!(tester.activity(), PaneActivity::WaitingForCommand);
    assert!(tester.finished_commands().is_empty());

    request_insert(&tester, default_shell(), "echo blocked");
    wait_for_refusal(&tester, InsertRefusalReason::DraftPresent);
    assert!(tester.command_line().contains("echo prepared"));

    tester.press_control('u');
    tester.wait_until("line is cleared", |tester| {
        !tester.command_line().contains("prepared")
    });
    let wrong_shell = match default_shell() {
        ShellId::Zsh => ShellId::Bash,
        _ => ShellId::Zsh,
    };
    request_insert(&tester, wrong_shell, "echo wrong-shell");
    wait_for_refusal(&tester, InsertRefusalReason::PaneChanged);
}

#[test]
fn project_command_insertion_refuses_busy_panes() {
    let tester = waiting_pane();
    let sleep_command = match cfg!(windows) {
        true => "Start-Sleep -Seconds 2",
        false => "sleep 2",
    };
    tester.enter(sleep_command);
    tester.wait_until("command is running", |tester| {
        tester.activity().is_running()
    });
    tester
        .engine
        .request(Request::ProjectCommands(ProjectCommandsRequest::Insert(
            InsertProjectCommand {
                pane: tester.pane,
                expected_shell: default_shell(),
                expected_folder: tester.home.clone(),
                command: "echo nope".into(),
            },
        )));
    tester.wait_until("busy refusal arrives", |tester| {
        tester.events().iter().any(|event| {
            matches!(
                event,
                Event::ProjectCommands(ProjectCommandsEvent::InsertRefused {
                    reason: InsertRefusalReason::PaneBusy,
                    ..
                })
            )
        })
    });
    tester.press_control('c');
}

fn launch_in_folder(
    tester: &PaneTester,
    folder: std::path::PathBuf,
    expected_folder: std::path::PathBuf,
) -> PaneId {
    let pane = PaneId::unique();
    tester
        .engine
        .request(Request::ProjectCommands(ProjectCommandsRequest::OpenPane(
            LaunchProjectCommand {
                launch: PaneLaunch {
                    pane,
                    shell: default_shell(),
                    folder,
                    first_command: None,
                    resumed_agent: None,
                    is_agent_wanted_now: false,
                },
                size: PaneSize {
                    columns: 100,
                    rows: 30,
                },
                command: "echo launched-once".into(),
                expected_folder,
            },
        )));
    pane
}

#[test]
fn project_command_launch_runs_once_in_expected_folder_and_stays_idle_on_wrong_folder() {
    let tester = waiting_pane();
    let target = tester.home.join("work");
    let other = tester.home.join("other");
    fs::create_dir(&target).unwrap();
    fs::create_dir(&other).unwrap();

    let good_pane = launch_in_folder(&tester, target.clone(), target);
    tester.wait_until("one-time launch finishes", |tester| {
        tester.events().iter().any(|event| {
            matches!(
                event,
                Event::Pane {
                    pane,
                    event: omegaterm_engine::contract::events::PaneEvent::CommandFinished(finished),
                } if *pane == good_pane && finished.text.as_deref() == Some("echo launched-once")
            )
        })
    });

    let wrong_pane = launch_in_folder(&tester, other, tester.home.clone());
    tester.wait_until("wrong folder leaves shell idle", |tester| {
        tester.events().iter().any(|event| {
            matches!(
                event,
                Event::ProjectCommands(ProjectCommandsEvent::LaunchNotRun {
                    pane,
                    reason: LaunchNotRunReason::WrongFolder,
                }) if *pane == wrong_pane
            )
        })
    });
}
