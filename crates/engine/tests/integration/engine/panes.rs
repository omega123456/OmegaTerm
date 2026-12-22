use std::thread;
use std::time::Duration;

use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::requests::{Request, VisiblePanes};
use omegaterm_engine::contract::shells::{Platform, ShellId};
use omegaterm_engine::folders::PersonalFolders;

use super::pane_tester::{PaneTester, Plan};

#[test]
fn the_shells_of_this_computer_are_found() {
    let shell = ShellId::system_default(Platform::current());
    let tester = PaneTester::start(Plan::for_shell(shell.clone()));
    tester.engine.request(Request::FindShells);
    tester.wait_until("the shells are found", |tester| {
        tester.events().iter().any(|event| {
            matches!(event, Event::ShellsFound(shells) if shells.iter().any(|found| found.id == shell))
        })
    });
}

#[test]
fn requests_for_later_parts_of_the_engine_are_harmless() {
    let shell = ShellId::system_default(Platform::current());
    let tester = PaneTester::start(Plan::for_shell(shell));
    tester
        .engine
        .request(Request::ReportVisiblePanes(VisiblePanes::default()));
    tester.run("echo fine");
    assert!(tester.output().contains("\nfine\n"));
}

const IDLE_TIME: Duration = Duration::from_millis(500);

#[test]
fn an_idle_pane_reports_nothing() {
    let shell = ShellId::system_default(Platform::current());
    let tester = PaneTester::start(Plan::for_shell(shell));
    tester.run("echo done");
    tester.wait_until_quiet();
    let events_before = tester.events().len();
    thread::sleep(IDLE_TIME);
    assert_eq!(tester.events().len(), events_before);
}

#[test]
fn message_files_are_removed_with_the_pane() {
    let shell = ShellId::system_default(Platform::current());
    let tester = PaneTester::start(Plan::for_shell(shell));
    tester.wait_for_command_line();
    let folder = PersonalFolders::in_home(&tester.home).pane_messages(tester.pane);
    assert!(folder.exists());
    tester.enter("exit");
    tester.wait_until("the files are gone", |_| !folder.exists());
}
