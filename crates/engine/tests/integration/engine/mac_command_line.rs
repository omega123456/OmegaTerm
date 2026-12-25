use std::fs;

use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::input::NamedKey;
use omegaterm_engine::contract::problems::Problem;
use omegaterm_engine::contract::shells::ShellId;

use super::pane_tester::{PaneTester, Plan, default_shell, waiting_pane};

const ROWS_WITHOUT_LIST: usize = 2;

#[test]
fn a_command_typed_ahead_moves_the_command_line_along() {
    for shell in [ShellId::Zsh, ShellId::Bash] {
        let tester = PaneTester::start(Plan::for_shell(shell));
        tester.wait_for_command_line();
        tester.enter("sleep 0.2");
        tester.wait_until("the command is in front", PaneTester::is_program_in_front);
        tester.enter("cd /usr");
        tester.wait_until("the folder has changed", |tester| {
            tester.command_line().trim() == "/usr\n❯"
        });
    }
}

#[test]
fn choosing_from_a_list_does_not_run_the_command() {
    let tester = waiting_pane();
    for file in ["listed-one", "listed-two"] {
        fs::write(tester.home.join(file), "").unwrap();
    }
    tester.ask_text("echo li");
    tester.wait_for_typed("echo li");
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
    tester.wait_for_typed("echo lost");
    tester.press_control('x');
    tester.wait_until("a new command line is there", |tester| {
        tester.command_line().trim() == "~\n❯"
    });
    tester.run("echo works");
    assert!(tester.output().contains("\nworks\n"));

    for _ in 0..3 {
        tester.ask_text("echo lost");
        tester.wait_for_typed("echo lost");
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
