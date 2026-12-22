use std::fs;
use std::path::Path;

use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::input::NamedKey;
use omegaterm_engine::contract::problems::Problem;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::shells::{Platform, ShellId};

use super::pane_tester::{PaneTester, Plan};

#[test]
fn a_history_that_cannot_be_saved_is_reported() {
    let tester = PaneTester::start(Plan {
        prepare_home: |home: &Path| {
            let folder = home.join(".omegaterm/data/fish/data");
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("fish"), "a file in the way").unwrap();
        },
        ..Plan::for_shell(ShellId::system_default(Platform::current()))
    });
    tester.engine.request(Request::ImportHistory);
    tester.wait_until("the problem is reported", |tester| {
        tester.events().iter().any(|event| {
            matches!(
                event,
                Event::ProblemFound(Problem::HistoryNotImported { .. })
            )
        })
    });
}

#[test]
fn an_open_command_line_offers_imported_commands() {
    let tester = PaneTester::start(Plan {
        prepare_home: |home: &Path| {
            fs::write(
                home.join(".zsh_history"),
                ": 1700000000:0;echo from an older shell\n",
            )
            .unwrap();
        },
        ..Plan::for_shell(ShellId::system_default(Platform::current()))
    });
    tester.wait_for_command_line();
    tester.engine.request(Request::ImportHistory);
    tester.wait_until("the history is imported", |tester| {
        tester
            .events()
            .contains(&Event::HistoryImported { entries: 1 })
    });
    tester.wait_until("the command is offered", |tester| {
        tester.press_named(NamedKey::Up);
        tester.wait_until_quiet();
        tester.command_line().contains("echo from an older shell")
    });
}
