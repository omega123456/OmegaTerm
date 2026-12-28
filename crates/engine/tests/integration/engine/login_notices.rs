use std::fs;

use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::input::NamedKey;
use omegaterm_engine::contract::remote::{LoginNotice, ServerName};

use super::pane_tester::PaneTester;
use super::ssh_sessions::{
    ZSH, begin_ssh_to, connected_to, leave_server, wait_for_plain_prompt, waiting_in,
};
use super::ssh_stand_in::{
    ROUTER, connections, cut_connection, server_home, suspend_ssh, wait_for_server,
};

const BASH: &str = "/bin/bash";

macro_rules! checks_that_depend_on_the_shell {
    ($shells:expr) => {
        shell_checks! {
            $shells =>
            a_login_is_noted_until_the_server_is_ready,
            a_login_that_fails_is_noted_until_the_next_command,
            a_lost_connection_is_noted_until_the_next_command,
            control_c_at_the_password_leaves_no_notice,
            a_suspended_connection_leaves_no_notice,
        }
    };
}

mod from_zsh {
    use crate::shell_checks::shell_checks;

    checks_that_depend_on_the_shell!([super::ZSH]);
}

mod from_bash {
    use crate::shell_checks::shell_checks;

    checks_that_depend_on_the_shell!([super::BASH]);
}

mod from_newer_bash {
    use crate::shell_checks::shell_checks;

    checks_that_depend_on_the_shell!(super::super::remote_shells::newer_bash());
}

pub fn notices(tester: &PaneTester) -> Vec<Option<LoginNotice>> {
    let events = tester.pane_events().into_iter();
    let notices = events.filter_map(|event| match event {
        PaneEvent::LoginNoticeChanged(notice) => Some(notice),
        _ => None,
    });
    notices.collect()
}

pub fn wait_for_notice(tester: &PaneTester, notice: Option<&LoginNotice>) {
    tester.wait_until(&format!("the notice is {notice:?}"), |tester| {
        notices(tester).last().and_then(Option::as_ref) == notice
    });
}

pub fn connecting(server: &str) -> LoginNotice {
    LoginNotice::Connecting(ServerName::new(server))
}

fn failed(server: &str) -> LoginNotice {
    LoginNotice::Failed(ServerName::new(server))
}

fn lost(server: &str) -> LoginNotice {
    LoginNotice::Lost(ServerName::new(server))
}

fn expect_the_notice_until_a_command_runs(tester: &PaneTester, notice: &LoginNotice) {
    tester.wait_for_command_line();
    tester.press_enter_and_wait_for_the_next_prompt();
    wait_for_notice(tester, Some(notice));
    tester.run("true");
    wait_for_notice(tester, None);
}

fn a_login_is_noted_until_the_server_is_ready(shell: &str) {
    let tester = waiting_in(shell);
    tester.enter("ssh secure");
    tester.wait_for_output("password:");
    assert_eq!(notices(&tester), [Some(connecting("secure"))]);
    tester.enter("open sesame");
    wait_for_server(&tester, Some("secure"));
    assert_eq!(notices(&tester), [Some(connecting("secure")), None]);
    leave_server(&tester, None);
    assert_eq!(notices(&tester).len(), 2);
}

fn a_login_that_fails_is_noted_until_the_next_command(shell: &str) {
    let tester = waiting_in(shell);
    fs::write(server_home(&tester.home, "web1").join("refuses"), "yes").unwrap();
    tester.enter("ssh web1");
    wait_for_notice(&tester, Some(&failed("web1")));
    let expected = [Some(connecting("web1")), Some(failed("web1"))];
    assert_eq!(notices(&tester), expected);
    expect_the_notice_until_a_command_runs(&tester, &failed("web1"));
}

fn a_lost_connection_is_noted_until_the_next_command(shell: &str) {
    let tester = waiting_in(shell);
    connected_to(&tester, "web1");
    cut_connection(&tester, "web1");
    wait_for_server(&tester, None);
    let expected = [Some(connecting("web1")), None, Some(lost("web1"))];
    assert_eq!(notices(&tester), expected);
    expect_the_notice_until_a_command_runs(&tester, &lost("web1"));
}

fn control_c_at_the_password_leaves_no_notice(shell: &str) {
    let tester = waiting_in(shell);
    tester.enter("ssh secure");
    tester.wait_for_output("password:");
    tester.press_control('c');
    tester.wait_for_command_line();
    assert_eq!(notices(&tester), [Some(connecting("secure")), None]);
}

fn a_suspended_connection_leaves_no_notice(shell: &str) {
    let tester = waiting_in(shell);
    connected_to(&tester, "web1");
    tester.enter("read answer");
    tester.wait_until("the command runs", |tester| tester.activity().is_running());
    suspend_ssh(&tester);
    wait_for_server(&tester, None);
    assert_eq!(notices(&tester), [Some(connecting("web1")), None]);
}

#[test]
fn an_interrupted_login_is_no_failure_whatever_its_status_is() {
    let tester = waiting_in(ZSH);
    let marker = server_home(&tester.home, "secure").join("notices-an-interrupt");
    fs::write(marker, "yes").unwrap();
    tester.enter("ssh secure");
    tester.wait_for_output("password:");
    tester.press_control('c');
    tester.wait_for_command_line();
    assert_eq!(notices(&tester), [Some(connecting("secure")), None]);
}

#[test]
fn a_refused_script_leaves_no_notice() {
    let tester = waiting_in(ZSH);
    tester.enter("ssh router");
    tester.wait_for_output("router>");
    assert_eq!(connections(&tester).len(), 2);
    assert_eq!(notices(&tester), [Some(connecting(ROUTER)), None]);
    tester.enter("exit");
    tester.wait_for_command_line();
    assert_eq!(notices(&tester).len(), 2);
}

#[test]
fn a_shell_without_hooks_ends_the_notice() {
    let tester = waiting_in(ZSH);
    begin_ssh_to(&tester, "old-server");
    wait_for_plain_prompt(&tester);
    assert_eq!(notices(&tester), [Some(connecting("old-server")), None]);
}

#[test]
fn a_second_server_that_is_lost_is_noted_on_the_first() {
    let tester = waiting_in(ZSH);
    connected_to(&tester, "web1");
    connected_to(&tester, "web2");
    cut_connection(&tester, "web2");
    wait_for_server(&tester, Some("web1"));
    wait_for_notice(&tester, Some(&lost("web2")));
    tester.run("true");
    wait_for_notice(&tester, None);
}

#[test]
fn the_next_login_replaces_the_notice_of_a_failed_one() {
    let tester = waiting_in(ZSH);
    fs::write(server_home(&tester.home, "web1").join("refuses"), "yes").unwrap();
    tester.enter("ssh web1; ssh web2");
    wait_for_server(&tester, Some("web2"));
    let expected = [
        Some(connecting("web1")),
        Some(failed("web1")),
        Some(connecting("web2")),
        None,
    ];
    assert_eq!(notices(&tester), expected);
    tester.press_named(NamedKey::Enter);
}
