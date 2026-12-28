use std::fs;

use omegaterm_engine::command_line::session::PaneInput;
use omegaterm_engine::contract::activity::PaneActivity;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::input::{
    KeyAction, KeyPress, Modifiers, MouseAction, MouseInput, NamedKey, Paste, PasteStyle,
    WheelDirection, WheelTurn,
};
use omegaterm_engine::contract::problems::Problem;
use omegaterm_engine::contract::requests::PaneRequest;
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::contract::snapshot::{FilePosition, GridPoint, Link, LinkTarget, TextArea};

use super::pane_tester::{PaneTester, named};
use super::stand_in;
use crate::running_programs::is_running;

const PLAIN_SHELL: &str = "#!/bin/bash\nexec /bin/bash --norc --noprofile -i\n";
const SHOW_KEYS: &str = "#!/usr/bin/python3
import os, tty
tty.setraw(0)
os.write(1, b'\\x1b[?1049h\\x1b[?1007h\\x1b[?1004h\\x1b[?2004hready\\r\\n')
while True:
    os.write(1, repr(os.read(0, 100)).encode() + b'\\r\\n')
";
const MOST_REPLY_BYTES: usize = 100_000;
const ASK_WITHOUT_READING: &str = r"#!/usr/bin/python3
import os, time, tty
tty.setraw(0)
for _ in range(200):
    os.write(1, b'\x1b[6n' * 1000)
os.write(1, b'asked by %d.' % os.getpid())
while not os.path.exists(os.environ['HOME'] + '/read'):
    time.sleep(0.001)
received = b''
while b'typed at the end' not in received:
    received += os.read(0, 65536)
replies = received.count(b'R') * len(b'\x1b[1;1R')
typed = received.replace(b'\x1b[1;1R', b'')
os.write(1, b'\r\nreplies: %d.\r\n%s' % (replies, typed))
time.sleep(60)
";

fn waiting_terminal() -> PaneTester {
    let tester = stand_in::start_program(ShellId::GitBash, PLAIN_SHELL);
    tester.wait_for_output("$");
    tester
}

fn link_in(tester: &PaneTester, text: &str) -> Option<Link> {
    let output = tester.output();
    let rows: Vec<&str> = output.lines().collect();
    let row = rows.iter().rposition(|row| row.contains(text)).unwrap();
    let column = rows[row].find(text).unwrap();
    let answers = |tester: &PaneTester| {
        let events = tester.pane_events();
        let links = events.into_iter().filter_map(|event| match event {
            PaneEvent::LinkFound(link) => Some(link),
            _ => None,
        });
        links.collect::<Vec<_>>()
    };
    let answered_before = answers(tester).len();
    tester.ask(PaneRequest::FindLink(GridPoint {
        area: TextArea::Output,
        visible_row: row,
        column,
    }));
    tester.wait_until("the link is answered", |tester| {
        answers(tester).len() > answered_before
    });
    answers(tester).pop().unwrap()
}

fn target_in(tester: &PaneTester, text: &str) -> Option<LinkTarget> {
    link_in(tester, text).map(|link| link.target)
}

#[test]
fn a_plain_terminal_runs_while_its_shell_has_programs() {
    let tester = waiting_terminal();
    assert!(tester.snapshot().command_line.is_none());
    assert_eq!(tester.activity(), PaneActivity::WaitingForCommand);
    tester.enter("sleep 0.6");
    tester.wait_until("the program is noticed", |tester| {
        tester.activity().is_running()
    });
    tester.wait_until("its end is noticed", |tester| {
        tester.activity() == PaneActivity::WaitingForCommand
    });
    let finished = tester.finished_commands();
    assert_eq!(finished.len(), 1);
    assert_eq!(finished[0].known_exit_status(), None);
}

#[test]
fn the_facts_of_a_plain_terminal_follow_its_programs() {
    let tester = waiting_terminal();
    fs::write(
        tester.home.join("agent.sh"),
        "printf '\\033]2;agent title\\007\\033]9;4;1;40\\007'; sleep 0.6\n",
    )
    .unwrap();
    tester.enter("bash agent.sh");
    tester.wait_until("the program is noticed", |tester| {
        tester.facts().command.running_since.is_some()
    });
    let screen = tester.facts().screen;
    assert_eq!(screen.title, "agent title");
    assert_eq!(screen.progress_code, "4;1;40");
    tester.wait_until("its end is noticed", |tester| {
        tester.facts().command.running_since.is_none()
    });
    tester.enter("true");
    tester.wait_until("the title is forgotten", |tester| {
        let screen = tester.facts().screen;
        screen.title.is_empty() && screen.progress_code.is_empty()
    });
}

#[test]
fn a_printed_command_is_shown_but_does_not_count_as_typed() {
    let tester = waiting_terminal();
    tester.enter(r"printf '\033]133;C;cmdline_url=planted\007'; read answer");
    tester.wait_until("the printed command is shown", |tester| {
        matches!(tester.activity(), PaneActivity::Running(command)
            if command.text.as_deref() == Some("planted"))
    });
    let command = tester.facts().command;
    assert!(command.running_since.is_some());
    assert_eq!(command.text, None);
}

#[test]
fn only_folders_that_exist_are_taken_over_from_a_program() {
    let tester = waiting_terminal();
    let invented = r"printf '\033]7;file:///a%20secret%20text\007'";
    let existing = r"printf '\033]7;file:///usr\007'";
    tester.enter(&format!("{invented}; {existing}"));

    tester.wait_until("the existing folder is reported", |tester| {
        tester
            .pane_events()
            .contains(&PaneEvent::FolderChanged("/usr".into()))
    });
    let folder_changes = tester
        .pane_events()
        .into_iter()
        .filter(|event| matches!(event, PaneEvent::FolderChanged(_)));
    assert_eq!(folder_changes.count(), 1);
}

#[test]
fn a_reported_folder_that_begins_with_two_slashes_is_taken_over_on_the_mac() {
    let tester = waiting_terminal();
    tester.enter(r"printf '\033]7;file:////usr/lib\007'");
    tester.wait_until("the folder is reported", |tester| {
        tester
            .pane_events()
            .contains(&PaneEvent::FolderChanged("//usr/lib".into()))
    });
}

#[test]
fn letting_go_of_enter_keeps_a_title_that_was_just_set() {
    let tester = waiting_terminal();
    tester.enter(r"printf '\033]2;new title\007'");
    tester.wait_until("the title has arrived", |tester| {
        tester.facts().screen.title == "new title"
    });
    tester.press(KeyPress {
        action: KeyAction::Release,
        ..named(NamedKey::Enter, Modifiers::default())
    });
    tester.type_text("typed afterwards");
    tester.wait_for_output("typed afterwards");
    assert_eq!(tester.facts().screen.title, "new title");
}

#[test]
fn programs_get_focus_wheel_and_marked_pastes() {
    let tester = stand_in::start_program(ShellId::GitBash, SHOW_KEYS);
    tester.wait_for_output("ready");
    tester.ask(PaneRequest::ChangeFocus { is_focused: false });
    tester.wait_for_output(r"\x1b[O");
    tester.ask(PaneRequest::ChangeFocus { is_focused: true });
    tester.wait_for_output(r"\x1b[I");
    tester.ask(PaneRequest::Paste(Paste {
        text: "a\nb".into(),
        style: PasteStyle::KeepLines,
    }));
    tester.wait_for_output(r"\x1b[200~a\rb\x1b[201~");
    tester.ask(PaneRequest::UseMouse(MouseInput {
        action: MouseAction::ScrollDown,
        point: GridPoint {
            area: TextArea::Output,
            visible_row: 0,
            column: 0,
        },
        modifiers: Modifiers::default(),
    }));
    tester.wait_until("three steps down have arrived", |tester| {
        tester.output().matches(r"\x1b[B").count() == 3
    });
}

fn number_after(output: &str, label: &str) -> Option<usize> {
    let (_, after_label) = output.split_once(label)?;
    let (number, _) = after_label.split_once('.')?;
    number.parse().ok()
}

#[test]
fn a_program_that_asks_without_reading_gets_few_replies_and_all_typed_text() {
    let tester = stand_in::start_program(ShellId::GitBash, ASK_WITHOUT_READING);
    tester.wait_for_output("asked by");
    tester.type_text("typed meanwhile, ");
    tester.type_text("typed at the end");

    fs::write(tester.home.join("read"), "").unwrap();

    tester.wait_for_output("typed meanwhile, typed at the end");
    let reply_bytes = number_after(&tester.output(), "replies: ").unwrap();
    assert!(reply_bytes > 0);
    assert!(reply_bytes < MOST_REPLY_BYTES, "{reply_bytes}");
}

#[test]
fn a_program_that_asks_without_reading_ends_with_its_pane() {
    let tester = stand_in::start_program(ShellId::GitBash, ASK_WITHOUT_READING);
    tester.wait_until("the program has asked", |tester| {
        number_after(&tester.output(), "asked by ").is_some()
    });
    let program = number_after(&tester.output(), "asked by ").unwrap();

    tester.tell_session(PaneInput::Close);

    tester.wait_until("the program has ended", |_| {
        !is_running(&program.to_string())
    });
}

fn wheel_turned_down_by(steps: usize) -> PaneRequest {
    PaneRequest::TurnWheel(WheelTurn {
        direction: WheelDirection::Down,
        steps,
        point: GridPoint {
            area: TextArea::Output,
            visible_row: 0,
            column: 0,
        },
        modifiers: Modifiers::default(),
    })
}

#[test]
fn a_full_screen_program_gets_an_arrow_key_for_each_step_in_one_go() {
    let tester = stand_in::start_program(ShellId::GitBash, SHOW_KEYS);
    tester.wait_for_output("ready");

    tester.ask(wheel_turned_down_by(5));

    let in_one_read = format!("b'{}'", r"\x1b[B".repeat(5));
    tester.wait_for_output(&in_one_read);
}

#[test]
fn a_program_with_a_mouse_gets_a_report_for_each_step_in_one_go() {
    let wants_mouse = SHOW_KEYS.replace("?1007h", "?1000h\\x1b[?1006h");
    let tester = stand_in::start_program(ShellId::GitBash, &wants_mouse);
    tester.wait_for_output("ready");

    tester.ask(wheel_turned_down_by(4));

    let in_one_read = format!("b'{}'", r"\x1b[<65;1;1M".repeat(4));
    tester.wait_for_output(&in_one_read);
}

#[test]
fn links_set_by_programs_and_long_paths_are_found() {
    let tester = waiting_terminal();
    let folder = tester
        .home
        .join("a-folder-with-a-long-name/and-another-folder-with-a-long-name");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("main.rs"), "").unwrap();
    fs::write(tester.home.join("own.txt"), "").unwrap();
    let file = folder.join("main.rs");
    let script = format!(
        "printf '\\033]8;;https://example.com/docs\\033\\\\the docs\\033]8;;\\033\\\\ end\\n'\n\
         printf '\\033]8;;file://{own}\\033\\\\a file\\033]8;;\\033\\\\\\n'\n\
         printf '\\033]8;;javascript:x\\033\\\\a trick\\033]8;;\\033\\\\\\n'\n\
         echo 'at {file}(12,7)'\n\
         echo 'in ~/own.txt:3 and (own.txt)'\n\
         echo 'all printed'\n",
        own = tester.home.join("own.txt").display(),
        file = file.display(),
    );
    fs::write(tester.home.join("print.sh"), script).unwrap();
    tester.enter("clear; . ./print.sh");
    tester.wait_for_output("\nall printed\n");

    let own_file = |position| {
        Some(LinkTarget::File {
            path: tester.home.join("own.txt"),
            position,
        })
    };
    let docs = link_in(&tester, "docs").unwrap();
    let address = LinkTarget::Address("https://example.com/docs".into());
    assert_eq!(docs.target, address);
    assert_eq!((docs.range.first.column, docs.range.last.column), (0, 7));
    assert_eq!(target_in(&tester, "a file"), own_file(None));
    assert_eq!(target_in(&tester, "a trick"), None);
    let third_line = FilePosition {
        line: 3,
        column: None,
    };
    assert_eq!(target_in(&tester, "own.txt:3"), own_file(Some(third_line)));
    assert_eq!(target_in(&tester, "own.txt)"), own_file(None));

    let position = FilePosition {
        line: 12,
        column: Some(7),
    };
    let expected = LinkTarget::File {
        path: file,
        position: Some(position),
    };
    assert_eq!(target_in(&tester, "a-folder"), Some(expected));
}

#[test]
fn a_shell_that_cannot_start_says_why() {
    let tester = waiting_terminal();
    fs::rename(tester.home.join("stand-in"), tester.home.join("moved")).unwrap();
    tester.enter("kill -9 $$");
    tester.wait_for_output("Press Enter to start it again.");
    tester.press_named(NamedKey::Enter);
    tester.wait_for_output("is missing. Press Enter");
    tester.wait_until("the pane has ended", |tester| {
        matches!(tester.activity(), PaneActivity::Ended(_))
    });
    tester.wait_for_output("Press Enter to start it again.");
    fs::rename(tester.home.join("moved"), tester.home.join("stand-in")).unwrap();
    tester.press_named(NamedKey::Enter);
    tester.wait_until("the shell runs again", |tester| {
        tester.activity() == PaneActivity::WaitingForCommand
    });
    let has_problem = tester
        .events()
        .iter()
        .any(|event| matches!(event, Event::ProblemFound(Problem::ShellNotStarted { .. })));
    assert!(has_problem, "{}", tester.output());
}
