use std::path::Path;
use std::sync::{Arc, Mutex};

use crossbeam_channel::unbounded;
use omegaterm_engine::contract::activity::ExitStatus;
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::contract::snapshot::Completion;
use omegaterm_engine::shells::adapter::{
    CompletionQuestion, LinkReceiver, ShellAdapter, ShellCommand,
};
use omegaterm_engine::shells::power_shell::{LinkMessage, PowerShell, receive_line};
use omegaterm_engine::shells::remote::connection::{AfterConnection, EndedConnection};
use serde_json::{Value, json};

use super::adapters::setup_for;

fn received(line: &str) -> Vec<LinkMessage> {
    let messages = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&messages);
    let receive: LinkReceiver = Arc::new(move |message| seen.lock().unwrap().push(message));
    receive_line(line, &receive);
    messages.lock().unwrap().clone()
}

fn after_ssh(status: i32) -> AfterConnection {
    AfterConnection {
        ended: EndedConnection {
            number: String::new(),
            status: ExitStatus(status),
        },
        connects_again: false,
        line: Some("Back on this computer.".into()),
    }
}

#[test]
fn requests_travel_as_one_line_each() {
    let mut shell = PowerShell::new(setup_for(ShellId::PowerShell, Path::new("/scripts")));
    let (link, requests) = unbounded();
    shell.use_link(link);
    let typed = shell
        .submit(&ShellCommand {
            text: "echo one\necho 'két'".into(),
            painted: "\x1b[1mecho".into(),
        })
        .unwrap();
    shell.ask_for_completions(CompletionQuestion {
        number: 7,
        text: "😀 Get-Ch",
        cursor: 8,
    });
    assert!(shell.clears_its_screen());
    assert!(shell.go_on_after_connection(&after_ssh(0)).is_empty());
    assert!(shell.go_on_after_connection(&after_ssh(255)).is_empty());

    assert!(typed.is_empty());
    let sent: Vec<Value> = requests
        .try_iter()
        .inspect(|line| assert!(!line.contains('\n')))
        .map(|line| serde_json::from_str(&line).unwrap())
        .collect();
    assert_eq!(
        sent,
        [
            json!({"kind": "run", "text": "echo one\necho 'két'", "painted": "\u{1b}[1mecho"}),
            json!({"kind": "complete", "number": 7, "text": "😀 Get-Ch", "cursor": 9}),
            json!({"kind": "clear"}),
            json!({"kind": "after_ssh", "connects_again": false, "line": "Back on this computer."}),
        ]
    );
}

#[test]
fn every_kind_of_single_quote_in_a_folder_is_doubled() {
    let shell = PowerShell::new(setup_for(ShellId::PowerShell, Path::new("/scripts")));
    assert_eq!(
        shell.change_folder(Path::new("a'b’c")),
        "Set-Location -LiteralPath 'a''b’’c'"
    );
}

#[test]
fn a_missing_link_is_an_error_instead_of_a_lost_command() {
    let mut shell = PowerShell::new(setup_for(ShellId::PowerShell7, Path::new("/scripts")));
    assert!(shell.submit(&ShellCommand::default()).is_err());
    assert!(shell.go_on_after_connection(&after_ssh(1)).is_empty());
    assert!(!shell.clears_its_screen());
}

#[test]
fn completions_are_placed_in_characters() {
    let line = json!({
        "kind": "completions",
        "number": 3,
        "start": 3,
        "length": 6,
        "items": [
            {"text": "Get-ChildItem", "tip": "Get-ChildItem [[-Path] <string[]>]"},
            {"text": "Get-Choice", "tip": ""},
            {"text": "Get-Chat", "tip": null},
        ],
    });
    let Some(LinkMessage::Completions(answer)) = received(&line.to_string()).pop() else {
        panic!("not completions");
    };
    assert_eq!(answer.number, 3);
    let found = answer.into_found("😀 Get-Ch");
    assert_eq!((found.start, found.length), (2, 6));
    assert_eq!(
        found.items[0],
        Completion {
            text: "Get-ChildItem".into(),
            description: Some("Get-ChildItem [[-Path] <string[]>]".into()),
        }
    );
    assert_eq!(found.items[1].description, None);
    assert_eq!(found.items[2].description, None);
}

#[test]
fn names_and_the_search_path_are_made_readable_for_fish() {
    let line = json!({
        "kind": "names",
        "commands": ["Get-ChildItem", "ls"],
        "variables": {"Path": "C:\\Windows;D:\\Tools\\bin;", "ProgramFiles(x86)": "x", "OWN": "1"},
    });
    let Some(LinkMessage::Names(names)) = received(&line.to_string()).pop() else {
        panic!("not names");
    };
    let names = names.into_shell_names();
    assert!(names.commands.contains("Get-ChildItem"));
    assert_eq!(names.variables["PATH"], "/c/Windows:/d/Tools/bin");
    assert_eq!(names.variables["OWN"], "1");
    assert_eq!(names.variables.len(), 2);
}

#[test]
fn unreadable_lines_are_ignored() {
    assert_eq!(
        received(r#"{"kind":"unfinished"}"#),
        [LinkMessage::Unfinished]
    );
    assert!(received("not json").is_empty());
    assert!(received(r#"{"kind":"surprise"}"#).is_empty());
}
