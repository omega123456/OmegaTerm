use std::path::Path;

use omegaterm_engine::shells::adapter::{ShellAdapter, ShellCommand};
use omegaterm_engine::shells::cmd::Cmd;

use super::adapters::setup_for;
use omegaterm_engine::contract::shells::ShellId;

fn cmd() -> Cmd {
    Cmd::new(setup_for(ShellId::Cmd, Path::new("/scripts")))
}

fn typed_lines(text: &str) -> Vec<String> {
    let mut cmd = cmd();
    let first = cmd
        .submit(&ShellCommand {
            text: text.into(),
            painted: String::new(),
        })
        .unwrap();
    std::iter::once(first)
        .chain(std::iter::from_fn(|| cmd.next_lines()))
        .map(|line| String::from_utf8(line).unwrap())
        .collect()
}

#[test]
fn unfinished_commands_are_recognised() {
    let cmd = cmd();
    for text in [
        "for %i in (1 2) do (",
        "if exist a.txt (",
        "echo a ^",
        "(echo one\necho two",
        "dir & (echo one",
        "for %i in (1",
    ] {
        assert!(cmd.is_unfinished(text), "{text}");
    }
}

#[test]
fn finished_commands_are_left_alone() {
    let cmd = cmd();
    for text in [
        "",
        "dir",
        "echo hello :(",
        "echo \"(\"",
        "echo a ^^",
        "for %i in (1 2) do (echo %i)",
        "rem for %i in (",
        ":: note (",
        "echo ^(",
    ] {
        assert!(!cmd.is_unfinished(text), "{text}");
    }
}

#[test]
fn each_command_waits_for_the_one_before() {
    assert_eq!(typed_lines("cd a\n\ndir"), ["cd a\r", "dir\r"]);
    assert_eq!(typed_lines(""), ["\r"]);
    assert_eq!(typed_lines("a\tb"), ["a    b\r"]);
    assert_eq!(
        typed_lines("for %n in (1) do (\necho %n\n)\necho done"),
        ["for %n in (1) do (\recho %n\r)\r", "echo done\r"]
    );
}

#[test]
fn a_cancelled_command_leaves_no_lines_waiting() {
    let mut cmd = cmd();
    let command = ShellCommand {
        text: "one\ntwo".into(),
        painted: String::new(),
    };
    cmd.submit(&command).unwrap();
    cmd.forget_waiting_lines();
    assert_eq!(cmd.next_lines(), None);
}

#[test]
fn aliases_made_with_doskey_are_remembered_until_they_are_removed() {
    let mut cmd = cmd();
    let mut submit = |text: &str| {
        cmd.submit(&ShellCommand {
            text: text.into(),
            ..ShellCommand::default()
        })
        .unwrap();
        cmd.aliases()
    };

    assert_eq!(
        submit("doskey ll=dir $*\nDOSKEY.EXE gs = git status"),
        ["gs", "ll"]
    );
    assert_eq!(submit("doskey /macros"), ["gs", "ll"]);
    assert_eq!(submit("doskey /exename=ftp.exe x=y"), ["gs", "ll"]);
    assert_eq!(submit("echo doskey a=b"), ["gs", "ll"]);
    assert_eq!(submit("doskey ll="), ["gs"]);
}

#[test]
fn cmd_may_only_report_its_prompt() {
    let cmd = cmd();
    assert!(cmd.may_send("prompt"));
    for kind in [
        "typed",
        "ready",
        "running",
        "entered",
        "unfinished",
        "names",
        "connecting",
        "switching",
        "disconnected",
        "",
    ] {
        assert!(!cmd.may_send(kind), "{kind}");
    }
}
