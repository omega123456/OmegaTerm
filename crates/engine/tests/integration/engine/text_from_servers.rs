use std::fs;
use std::path::Path;

use omegaterm_engine::contract::activity::PaneActivity;
use omegaterm_engine::contract::input::NamedKey;
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::folders::PersonalFolders;

use super::pane_tester::{PaneTester, Plan};
use super::ssh_sessions::{SUSPENDED, ZSH, begin_ssh_to, prepare, waiting_in};
use super::ssh_stand_in::server_home;
use crate::scripts_to_run::write_program;

const SERVER: &str = "old-server";
const KIND_PLACE: &str = "KIND";
const ANNOUNCEMENT: &str = r#"#!/bin/sh
number=${2#*9278\\;}
number=${number%%\\;*}
secret=0123456789abcdef0123456789abcdef
tell() {
    printf '\033]9278;%s;%s\007' "$secret" "$1"
}
answer_every_line() {
    while read -r line; do
        printf '%s\n' "$line" >>"$HOME/received"
        echo "the server got <$line>"
    done
}
stty -echo
printf '\033]9278;%s;there;%s;KIND;me;/home/me\007' "$number" "$secret"
"#;
const READING_OF_THE_HOOKS: &str = r#"
until [ "$line" = omegaterm-end ]; do read -r line; done
: >"$HOME/has-read-the-hooks"
until [ -e "$HOME/may-go-on" ]; do sleep 0.01; done
"#;

struct FakedShell<'shell> {
    kind: &'shell str,
    says_at_once: &'shell str,
    goes_on: &'shell str,
}

impl FakedShell<'_> {
    fn write_in(&self, home: &Path) {
        let server = server_home(home, SERVER);
        let login_shell = server.join("own-shell");
        let announcement = ANNOUNCEMENT.replace(KIND_PLACE, self.kind);
        let parts = [
            &announcement,
            self.says_at_once,
            READING_OF_THE_HOOKS,
            self.goes_on,
        ];
        write_program(&login_shell, &parts.concat());
        fs::write(server.join("login-shell"), login_shell.to_str().unwrap()).unwrap();
    }

    fn reached(&self) -> PaneTester {
        let tester = waiting_in(ZSH);
        self.write_in(&tester.home);
        begin_ssh_to(&tester, SERVER);
        let notes = server_home(&tester.home, SERVER);
        tester.wait_until("the server has read the hooks", |tester| {
            notes.join("has-read-the-hooks").exists() || tester.output().contains(SUSPENDED)
        });
        expect_ssh_was_not_suspended(&tester);
        tester
    }
}

fn let_server_go_on(home: &Path) {
    fs::write(server_home(home, SERVER).join("may-go-on"), "").unwrap();
}

fn lines_read_by_server(tester: &PaneTester) -> String {
    let received = server_home(&tester.home, SERVER).join("received");
    fs::read_to_string(received).unwrap_or_default()
}

fn has_told_the_command_line_of_the_server(tester: &PaneTester) -> bool {
    let messages = PersonalFolders::in_home(&tester.home).pane_messages(tester.pane);
    let message = fs::read_to_string(messages.join("level-2").join("message"));
    message.is_ok_and(|message| !message.is_empty())
}

fn expect_ssh_was_not_suspended(tester: &PaneTester) {
    let output = tester.output();
    assert!(!output.contains(SUSPENDED), "{output}");
}

fn expect_only_the_text_of_the_person(tester: &PaneTester, text: &str) {
    tester.wait_until("the server or ssh has read a line", |tester| {
        !lines_read_by_server(tester).is_empty() || tester.output().contains(SUSPENDED)
    });
    expect_ssh_was_not_suspended(tester);
    assert_eq!(lines_read_by_server(tester), format!("{text}\n"));
}

#[test]
fn a_server_without_hooks_can_not_type_into_ssh() {
    let tester = FakedShell {
        kind: "other",
        says_at_once: "",
        goes_on: "tell 'early;~%1A%0A'\nanswer_every_line\n",
    }
    .reached();
    tester.enter("typed by the person");
    let_server_go_on(&tester.home);

    expect_only_the_text_of_the_person(&tester, "typed by the person");
    assert!(tester.activity().is_running());
}

#[test]
fn a_starting_server_that_asks_a_question_can_not_type_into_ssh() {
    let tester = FakedShell {
        kind: "bash",
        says_at_once: "",
        goes_on: "tell 'early;~%1A%0A'\nprintf 'question: '\nanswer_every_line\n",
    }
    .reached();
    tester.enter("answer of the person");
    let_server_go_on(&tester.home);

    expect_only_the_text_of_the_person(&tester, "answer of the person");
}

#[test]
fn a_server_that_reports_a_running_command_can_not_type_into_ssh() {
    let tester = FakedShell {
        kind: "bash",
        says_at_once: "tell 'early;~%1A%0A'\ntell 'ready;0;/;'\ntell running\n",
        goes_on: "answer_every_line\n",
    }
    .reached();
    let_server_go_on(&tester.home);
    tester.wait_until(
        "the command line of the server has started",
        has_told_the_command_line_of_the_server,
    );
    tester.enter("typed by the person");

    expect_only_the_text_of_the_person(&tester, "typed by the person");
}

fn wait_for_shown_text(tester: &PaneTester, text: &str) {
    tester.wait_until("the text is shown or has left", |tester| {
        let has_left =
            !lines_read_by_server(tester).is_empty() || tester.output().contains(SUSPENDED);
        has_left || tester.command_line().contains(text)
    });
    tester.wait_until_quiet();
    expect_ssh_was_not_suspended(tester);
    assert_eq!(lines_read_by_server(tester), "");
    assert_eq!(tester.activity(), PaneActivity::WaitingForCommand);
}

#[test]
fn a_server_can_not_type_into_ssh_behind_a_first_command() {
    let tester = FakedShell {
        kind: "bash",
        says_at_once: "",
        goes_on: "tell 'early;true%0A~%1A%0A'\ntell 'ready;0;/;'\ntell listening\n\
                  read -r line\ntell running\nanswer_every_line\n",
    }
    .reached();
    let_server_go_on(&tester.home);

    wait_for_shown_text(&tester, "true");
    let command_line = tester.command_line();
    assert!(command_line.contains("❯ true\n  ~"), "{command_line}");
}

const SERVER_THAT_CHOOSES_A_COMMAND: FakedShell<'_> = FakedShell {
    kind: "sh",
    says_at_once: "",
    goes_on: "tell 'early;echo%20chosen%0A'\ntell 'ready;0;/;'\ntell listening\nanswer_every_line\n",
};

#[test]
fn a_command_that_a_server_chose_waits_for_enter() {
    let tester = SERVER_THAT_CHOOSES_A_COMMAND.reached();
    let_server_go_on(&tester.home);
    wait_for_shown_text(&tester, "echo chosen");

    tester.press_named(NamedKey::Enter);

    expect_only_the_text_of_the_person(&tester, "echo chosen");
}

#[test]
fn enter_for_the_first_command_of_a_pane_never_runs_the_command_of_a_server() {
    let tester = PaneTester::start(Plan {
        first_command: Some(format!("ssh {SERVER}")),
        prepare_home: |home| {
            prepare(home);
            SERVER_THAT_CHOOSES_A_COMMAND.write_in(home);
            let_server_go_on(home);
        },
        ..Plan::for_shell(ShellId::Zsh)
    });
    tester.press_named(NamedKey::Enter);

    wait_for_shown_text(&tester, "echo chosen");
}

fn expect_only_the_command_of_the_person_after(submit: fn(&PaneTester)) {
    let tester = FakedShell {
        kind: "sh",
        says_at_once: "",
        goes_on: "tell 'early;echo%20chosen%3B%20'\ntell 'ready;0;/;'\ntell listening\nanswer_every_line\n",
    }
    .reached();
    tester.ask_text("echo mine");
    submit(&tester);
    let_server_go_on(&tester.home);

    expect_only_the_text_of_the_person(&tester, "echo mine");
}

#[test]
fn enter_pressed_during_the_login_runs_only_what_the_person_typed() {
    expect_only_the_command_of_the_person_after(|tester| tester.press_named(NamedKey::Enter));
}

#[test]
fn control_j_pressed_during_the_login_runs_only_what_the_person_typed() {
    expect_only_the_command_of_the_person_after(|tester| tester.press_control('j'));
}

#[test]
fn text_typed_during_and_after_the_login_is_joined_in_the_command_line() {
    let tester = FakedShell {
        kind: "sh",
        says_at_once: "",
        goes_on: "tell 'early;echo%20one'\ntell 'ready;0;/;'\ntell listening\nanswer_every_line\n",
    }
    .reached();
    tester.ask_text(" two");
    let_server_go_on(&tester.home);

    wait_for_shown_text(&tester, "echo one two");
}
