use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use omegaterm_engine::command_line::session::{PaneInput, SessionOptions};
use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::remote::{RepeatableLogin, ServerName, ServerSplit};
use omegaterm_engine::contract::shells::ShellId;

use super::pane_tester::{PaneTester, usual_settings};
use super::remote_shells::newer_bash;
use super::ssh_sessions::{LINUX, ZSH, prepare, waiting_in};
use super::ssh_stand_in::{server_home, wait_for_server};
use super::stand_in::{self, RecordedOutput, StandIn};
use super::user_stand_ins::{self, TidyTester, User};

const BASH: &str = "/bin/bash";

macro_rules! checks_that_depend_on_the_shell {
    ($shells:expr) => {
        shell_checks! {
            $shells =>
            a_plain_call_is_repeated_as_typed,
            an_alias_is_repeated_as_a_plain_call,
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

    checks_that_depend_on_the_shell!(super::newer_bash());
}

pub fn latest_split(tester: &PaneTester) -> Option<ServerSplit> {
    let events = tester.pane_events().into_iter().rev();
    let mut changes = events.filter_map(|event| match event {
        PaneEvent::ServerSplitChanged(split) => Some(split),
        _ => None,
    });
    changes.next().flatten()
}

fn split_to(command: &str, folder: PathBuf) -> Option<ServerSplit> {
    Some(ServerSplit::Repeats(RepeatableLogin {
        server: ServerName::new("web1"),
        command: command.into(),
        folder: Some(folder),
    }))
}

fn log_in(tester: &PaneTester, call: &str) {
    tester.enter(call);
    wait_for_server(tester, Some("web1"));
}

fn split_after(tester: &PaneTester, call: &str) -> Option<ServerSplit> {
    log_in(tester, call);
    let split = latest_split(tester);
    leave(tester);
    split
}

fn leave(tester: &PaneTester) {
    tester.enter("exit");
    wait_for_server(tester, None);
    assert_eq!(latest_split(tester), None);
}

fn a_plain_call_is_repeated_as_typed(shell: &str) {
    let tester = waiting_in(shell);
    let call = "ssh -J jump -i 'key file' web1";
    log_in(&tester, call);
    let home = server_home(&tester.home, "web1");
    assert_eq!(latest_split(&tester), split_to(call, home.clone()));
    tester.run("cd 'some folder'");
    assert_eq!(
        latest_split(&tester),
        split_to(call, home.join("some folder"))
    );
    leave(&tester);
}

fn an_alias_is_repeated_as_a_plain_call(shell: &str) {
    let tester = waiting_in(shell);
    let home = server_home(&tester.home, "web1");
    tester.run("alias s='ssh -p 2222'; alias j='ssh -J jump'");
    assert_eq!(
        split_after(&tester, "s deploy@web1"),
        split_to("ssh -l deploy -p 2222 web1", home)
    );
    assert_eq!(
        split_after(&tester, "j web1"),
        Some(ServerSplit::NotRepeatable)
    );
}

#[test]
fn a_longer_line_and_a_variable_lead_to_a_plain_call() {
    let tester = waiting_in(ZSH);
    let home = server_home(&tester.home, "web1");
    tester.run("server=deploy@web1; jump=jump");
    for call in ["ssh $server", "cd / && ssh deploy@web1"] {
        let expected = split_to("ssh -l deploy -p 22 web1", home.clone());
        assert_eq!(split_after(&tester, call), expected, "{call}");
    }
    assert_eq!(
        split_after(&tester, "ssh -J $jump web1"),
        Some(ServerSplit::NotRepeatable)
    );
}

#[test]
fn an_alias_of_this_pane_for_ssh_itself_is_not_forgotten() {
    let tester = waiting_in(ZSH);
    let home = server_home(&tester.home, "web1");
    tester.run("alias ssh='ssh -p 2222'");
    assert_eq!(
        split_after(&tester, "ssh deploy@web1"),
        split_to("ssh -l deploy -p 2222 web1", home)
    );
}

#[test]
fn a_server_behind_another_one_can_not_be_repeated() {
    let tester = waiting_in(ZSH);
    let home = server_home(&tester.home, "web1");
    log_in(&tester, "ssh web1");
    tester.enter("ssh web2");
    wait_for_server(&tester, Some("web2"));
    assert_eq!(latest_split(&tester), Some(ServerSplit::NotRepeatable));
    tester.enter("exit");
    wait_for_server(&tester, Some("web1"));
    assert_eq!(latest_split(&tester), split_to("ssh web1", home));
}

#[test]
fn a_login_from_a_distribution_can_be_repeated() {
    let tester = stand_in::start(StandIn {
        prepare_home: prepare,
        ..StandIn::of(ShellId::Wsl("Ubuntu".into()), LINUX)
    });
    tester.wait_for_command_line();
    let home = server_home(&tester.home, "web1");
    assert_eq!(split_after(&tester, "ssh web1"), split_to("ssh web1", home));
}

#[test]
fn a_split_stays_here_while_the_setting_for_ssh_is_off() {
    let tester = waiting_in(ZSH);
    log_in(&tester, "ssh web1");
    assert!(latest_split(&tester).is_some());
    let mut settings = usual_settings();
    settings.general.ssh_command_line = false;
    let options = SessionOptions::new(&settings, None);
    tester.tell_session(PaneInput::UseOptions(options));
    tester.wait_until("the split stays on this computer", |tester| {
        latest_split(tester).is_none()
    });
}

const USER: &str = "bob";

fn prepare_with_another_user(home: &Path) {
    prepare(home);
    user_stand_ins::install(home);
    let user = User {
        name: USER,
        login_shell: BASH,
    };
    user_stand_ins::add_user(home, &user);
    for folder in [home, &server_home(home, "web1")] {
        user_stand_ins::write_start_files(home, folder, "");
    }
}

fn waiting_with_another_user() -> TidyTester {
    let tester = TidyTester(stand_in::start(StandIn {
        prepare_home: prepare_with_another_user,
        ..StandIn::of(ShellId::Zsh, "#!/bin/sh\nexec /bin/zsh \"$@\"\n")
    }));
    tester.wait_for_command_line();
    tester
}

fn become_another_user(tester: &PaneTester) {
    tester.enter(&format!("su - {USER}"));
    tester.wait_until("the command line of the other user is there", |tester| {
        tester.command_line().starts_with(USER)
    });
}

#[test]
fn another_user_on_the_server_repeats_the_login_with_the_folder_shown() {
    let tester = waiting_with_another_user();
    log_in(&tester, "ssh web1");
    become_another_user(&tester);
    let home = user_stand_ins::home_of(&tester.home, USER);
    assert_eq!(latest_split(&tester), split_to("ssh web1", home));
}

#[test]
fn a_login_of_another_user_here_can_not_be_repeated() {
    let tester = waiting_with_another_user();
    become_another_user(&tester);
    assert_eq!(latest_split(&tester), None);
    log_in(&tester, "ssh web1");
    assert_eq!(latest_split(&tester), Some(ServerSplit::NotRepeatable));
}

fn secret_of_the_server(record: &RecordedOutput) -> String {
    let stream = String::from_utf8_lossy(&record.lock().unwrap()).into_owned();
    let after = stream.split(";there;").nth(1).unwrap();
    after.split(';').next().unwrap().into()
}

fn repeated_commands(tester: &PaneTester) -> Vec<String> {
    let events = tester.pane_events().into_iter();
    let commands = events.filter_map(|event| match event {
        PaneEvent::ServerSplitChanged(Some(ServerSplit::Repeats(login))) => Some(login.command),
        _ => None,
    });
    commands.collect()
}

#[test]
fn a_server_can_not_choose_what_a_split_repeats() {
    let record = RecordedOutput::default();
    let tester = stand_in::start(StandIn {
        prepare_home: prepare,
        record: Arc::clone(&record),
        ..StandIn::of(ShellId::Zsh, "#!/bin/sh\nexec /bin/zsh \"$@\"\n")
    });
    tester.wait_for_command_line();
    log_in(&tester, "ssh web1");
    let secret = secret_of_the_server(&record);
    let number = "0".repeat(32);
    let secret_of_evil = "1".repeat(32);
    let faked = [
        "133;C;cmdline_url=ssh%20evil".into(),
        format!("9278;{secret};connecting;{number};evil;evil;22;evil;"),
        format!("9278;{number};there;{secret_of_evil};bash;evil;/evil"),
        format!("9278;{secret_of_evil};ready;0;/evil;"),
    ];
    let faked = faked.map(|message| format!("\x1b]{message}\x07"));
    let file = server_home(&tester.home, "web1").join("faked");
    fs::write(file, faked.concat()).unwrap();

    tester.enter("cat faked -");

    tester.wait_until("the server imitates another one", |tester| {
        latest_split(tester) == Some(ServerSplit::NotRepeatable)
    });
    assert_eq!(repeated_commands(&tester), ["ssh web1"]);
}
