use omegaterm_engine::contract::activity::ExitStatus;

use super::checks::start;
use super::checks_elsewhere::private_folder_of;
use super::commands::SERVER;
use crate::engine::pane_tester::PaneTester;

const ASKS_NOTHING: &str = "sudo -n true";
const ROOT_ON_THE_SERVER: &str = "root@";
const ROOT: &str = "0";
const SHOWS_USER_NUMBER: &str = "echo \"user: $(id -u)\"";
const USER_NUMBER_MARK: &str = "user: ";

fn start_where_sudo_asks_nothing() -> Option<PaneTester> {
    let tester = start(&SERVER)?;
    if is_root(&tester) {
        println!("left out: the login on the server is root already");
        return None;
    }
    let answer = tester.run(ASKS_NOTHING);
    if answer.exit_status != ExitStatus::SUCCESS {
        println!("left out: sudo on the server is missing or asks for a password");
        return None;
    }
    Some(tester)
}

fn is_root(tester: &PaneTester) -> bool {
    tester.run(SHOWS_USER_NUMBER);
    let output = tester.output();
    let mut numbers = output
        .lines()
        .filter_map(|row| row.strip_prefix(USER_NUMBER_MARK));
    numbers.next_back() == Some(ROOT)
}

fn become_root(tester: &PaneTester, call: &str) {
    tester.enter(call);
    wait_for_root(tester);
    assert!(is_root(tester), "{call}");
}

fn wait_for_root(tester: &PaneTester) {
    tester.wait_until("root has a command line", |tester| {
        tester.command_line().starts_with(ROOT_ON_THE_SERVER)
    });
}

fn wait_for_the_earlier_user(tester: &PaneTester) {
    tester.wait_until("the earlier user has a command line", |tester| {
        let has_command_line = tester.snapshot().command_line.is_some();
        has_command_line && !tester.command_line().starts_with(ROOT_ON_THE_SERVER)
    });
    assert!(!is_root(tester));
}

fn expect_the_command_line_of_root(call: &str) {
    let Some(tester) = start_where_sudo_asks_nothing() else {
        return;
    };
    become_root(&tester, call);
    tester.enter("exit 3");
    wait_for_the_earlier_user(&tester);
    let finished = tester.finished_commands();
    assert!(
        finished
            .iter()
            .any(|command| command.exit_status == ExitStatus(3))
    );
    assert!(!tester.output().contains("omegaterm-"));
}

#[test]
fn sudo_s_brings_the_command_line_and_leads_back() {
    expect_the_command_line_of_root("sudo -s");
}

#[test]
fn sudo_i_brings_the_command_line_and_leads_back() {
    expect_the_command_line_of_root("sudo -i");
}

#[test]
fn sudo_su_brings_the_command_line_and_leads_back() {
    expect_the_command_line_of_root("sudo su -");
}

#[test]
fn a_named_shell_brings_the_command_line_and_leads_back() {
    expect_the_command_line_of_root("sudo bash");
}

#[test]
fn a_suspended_root_shell_returns() {
    let Some(tester) = start_where_sudo_asks_nothing() else {
        return;
    };
    become_root(&tester, "sudo -s");
    tester.enter("suspend");
    wait_for_the_earlier_user(&tester);
    tester.enter("fg");
    tester.wait_until("the shell of root goes on", |tester| {
        tester.activity().is_running()
    });
    tester.enter("");
    wait_for_root(&tester);
}

#[test]
fn root_leaves_no_folder_behind() {
    let Some(tester) = start_where_sudo_asks_nothing() else {
        return;
    };
    become_root(&tester, "sudo -i");
    let folder = private_folder_of(&tester);
    tester.enter("exit");
    wait_for_the_earlier_user(&tester);
    let looked = tester.run(&format!("sudo -n test -e {folder}"));
    assert_eq!(looked.exit_status, ExitStatus(1));
}
