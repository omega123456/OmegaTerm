use std::fs;

use omegaterm_engine::contract::activity::PaneActivity;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::input::{KeyboardLayout, Modifiers, NamedKey, Paste, PasteStyle};
use omegaterm_engine::contract::problems::Problem;
use omegaterm_engine::contract::requests::{PaneRequest, Request};
use omegaterm_engine::contract::shells::{Platform, ShellId};

use super::pane_tester::{PaneTester, Plan, character_with, named};

#[cfg(unix)]
const ROWS_WITHOUT_LIST: usize = 2;
const PRINTABLE_CHARACTERS_OF_LAYOUTS: [&str; 6] = [
    "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789",
    "`~!@#$%^&*()-_=+[]{}\\|;:'\",.<>/?£¬¦€",
    "äöüßÄÖÜ§°´²³µ",
    "éèçàùâêîôûëïüÉÈÇÀÙ¨¤",
    "áéíóöőúüűÁÉÍÓÖŐÚÜŰđĐłŁ×÷¸˝˛˙",
    "ąćęłńóśźżĄĆĘŁŃÓŚŹŻ",
];

fn default_shell() -> ShellId {
    ShellId::system_default(Platform::current())
}

fn waiting_pane() -> PaneTester {
    let tester = PaneTester::start(Plan::for_shell(default_shell()));
    tester.wait_for_command_line();
    tester
}

fn wait_for_typed(tester: &PaneTester, text: &str) {
    tester.wait_until(&format!("the command line has {text:?}"), |tester| {
        tester.command_line().contains(text)
    });
}

#[test]
fn every_character_of_common_keyboards_arrives_unchanged() {
    let tester = waiting_pane();
    for characters in PRINTABLE_CHARACTERS_OF_LAYOUTS {
        tester.type_text("'");
        tester.type_text(characters);
        wait_for_typed(&tester, characters);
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
    wait_for_typed(&tester, "'a@b");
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
    wait_for_typed(&tester, "echo one\necho two\necho three\n");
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
    wait_for_typed(&tester, "echo pasted\necho [31mlines\n");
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
    wait_for_typed(&tester, "echo remembered");
    tester.press_control('c');
    tester.ask_text("echo rem");
    tester.wait_until("the rest is suggested", |tester| {
        tester.has_command_line_colour("embered", "fish_color_autosuggestion")
    });
}

#[cfg(unix)]
#[test]
fn a_command_typed_ahead_moves_the_command_line_along() {
    for shell in [ShellId::Zsh, ShellId::Bash] {
        let tester = PaneTester::start(Plan::for_shell(shell));
        tester.wait_for_command_line();
        tester.enter("sleep 0.2");
        tester.wait_until("the command is in front", PaneTester::is_program_in_front);
        tester.enter("cd /usr");
        tester.wait_until("the folder has changed", |tester| {
            tester.command_line().trim() == "/usr"
        });
    }
}

#[cfg(unix)]
#[test]
fn choosing_from_a_list_does_not_run_the_command() {
    let tester = waiting_pane();
    for file in ["listed-one", "listed-two"] {
        fs::write(tester.home.join(file), "").unwrap();
    }
    tester.ask_text("echo li");
    wait_for_typed(&tester, "echo li");
    tester.press_named(NamedKey::Tab);
    tester.wait_until("the list is open", |tester| {
        tester.command_line_rows() > ROWS_WITHOUT_LIST
    });
    tester.press_named(NamedKey::Tab);
    tester.wait_until("the first entry is chosen", |tester| {
        tester.command_line().contains("echo listed-one\n")
    });
    tester.press_named(NamedKey::Enter);
    tester.wait_until("the list is closed", |tester| {
        tester.command_line_rows() == ROWS_WITHOUT_LIST
    });
    assert!(tester.command_line().contains("echo listed-one\n"));
    assert!(tester.finished_commands().is_empty());
    tester.press_named(NamedKey::Enter);
    tester.wait_for_output("\nlisted-one\n");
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
fn clearing_the_screen_keeps_the_typed_text() {
    let tester = waiting_pane();
    tester.run("echo before");
    tester.ask_text("echo kept");
    wait_for_typed(&tester, "echo kept");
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
        tester.command_line().trim() == "~"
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

#[cfg(unix)]
#[test]
fn a_command_line_that_stops_starts_again() {
    let tester = PaneTester::start(Plan {
        prepare_home: |home| {
            fs::create_dir_all(home.join(".omegaterm")).unwrap();
            let bindings = "bind ctrl-x 'kill -9 $fish_pid'\n";
            fs::write(home.join(".omegaterm/input.fish"), bindings).unwrap();
        },
        ..Plan::for_shell(default_shell())
    });
    tester.wait_for_command_line();
    tester.ask_text("echo lost");
    wait_for_typed(&tester, "echo lost");
    tester.press_control('x');
    tester.wait_until("a new command line is there", |tester| {
        tester.command_line().trim() == "~"
    });
    tester.run("echo works");
    assert!(tester.output().contains("\nworks\n"));

    for _ in 0..3 {
        tester.ask_text("echo lost");
        wait_for_typed(&tester, "echo lost");
        tester.press_control('x');
        tester.wait_until("the command line has stopped", |tester| {
            !tester.command_line().contains("echo lost")
        });
    }
    tester.wait_until("the problem is reported", |tester| {
        tester.events().iter().any(|event| {
            matches!(event, Event::ProblemFound(Problem::ShellNotStarted { reason, .. })
                if reason.starts_with("the command line stopped"))
        })
    });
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
    wait_for_typed(&tester, "first second");
    let alt = Modifiers {
        alt: true,
        ..Modifiers::default()
    };
    let option_character = cfg!(unix).then_some("∫");
    tester.press(character_with('b', alt, option_character));
    tester.type_text("X");
    wait_for_typed(&tester, "first Xsecond");
}
