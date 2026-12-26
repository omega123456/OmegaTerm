use omegaterm_engine::contract::activity::ExitStatus;
use omegaterm_engine::contract::agents::{Percentage, Progress, ProgressKind};
use omegaterm_engine::shells::posix_paths::path_from_fish;
use omegaterm_engine::terminal::messages::{ProgressReport, Scanner, StandardMessage, StreamPiece};
use proptest::prelude::*;

const SECRET: &str = "s3cret";

fn split(text: &str) -> Vec<StreamPiece> {
    Scanner::new(SECRET.into()).split(text.as_bytes())
}

fn screen_text(pieces: &[StreamPiece]) -> String {
    pieces
        .iter()
        .filter_map(|piece| match piece {
            StreamPiece::Screen(bytes) => Some(String::from_utf8_lossy(bytes).into_owned()),
            _ => None,
        })
        .collect()
}

fn standard_messages(text: &str) -> Vec<StandardMessage> {
    split(text)
        .into_iter()
        .filter_map(|piece| match piece {
            StreamPiece::Standard(message) => Some(message),
            _ => None,
        })
        .collect()
}

#[test]
fn own_messages_are_taken_out_in_order() {
    let pieces = split("before\x1b]9278;s3cret;ready;7;%2Ftmp%2F%C3%A1%20b;\x07after");
    let [
        StreamPiece::Screen(before),
        StreamPiece::Message(message),
        StreamPiece::Screen(after),
    ] = pieces.as_slice()
    else {
        panic!("{pieces:?}");
    };
    assert_eq!(before, b"before");
    assert_eq!(after, b"after");
    assert_eq!(message.kind, "ready");
    assert_eq!(message.values(), ["7", "/tmp/á b", ""]);
}

#[test]
fn messages_without_the_secret_disappear() {
    let pieces = split("a\x1b]9278;ready;0;/fake\x07b\x1b]9278;wrong;ready\x1b\\c");
    assert_eq!(pieces, [StreamPiece::Screen(b"abc".to_vec())]);
}

fn secrets_of_messages(pieces: &[StreamPiece]) -> Vec<&str> {
    pieces
        .iter()
        .filter_map(|piece| match piece {
            StreamPiece::Message(message) => Some(message.secret.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn messages_of_several_secrets_are_told_apart_until_one_is_removed() {
    const OTHER_SECRET: &str = "0ther";
    let ready = "\x1b]9278;s3cret;ready\x07\x1b]9278;0ther;ready\x07\x1b]9278;wrong;ready\x07";
    let mut scanner = Scanner::new(SECRET.into());
    assert_eq!(
        secrets_of_messages(&scanner.split(ready.as_bytes())),
        [SECRET]
    );

    scanner.accept(OTHER_SECRET.into());
    assert_eq!(
        secrets_of_messages(&scanner.split(ready.as_bytes())),
        [SECRET, OTHER_SECRET]
    );

    scanner.stop_accepting(OTHER_SECRET);
    let (begin, end) = ready.split_at(ready.len() / 2);
    let mut pieces = scanner.split(begin.as_bytes());
    pieces.extend(scanner.split(end.as_bytes()));
    assert_eq!(secrets_of_messages(&pieces), [SECRET]);
}

#[test]
fn a_secret_that_a_message_brings_counts_for_the_next_message() {
    let stream = "a\x1b]9278;s3cret;connecting;0ther\x07b\x1b]9278;0ther;there\x07c";
    let mut scanner = Scanner::new(SECRET.into());
    scanner.add(stream.as_bytes());

    let first = scanner.pieces_up_to_a_message();
    assert_eq!(secrets_of_messages(&first), [SECRET]);
    assert_eq!(screen_text(&first), "a");

    scanner.accept("0ther".into());
    let second = scanner.pieces_up_to_a_message();
    assert_eq!(secrets_of_messages(&second), ["0ther"]);
    assert_eq!(screen_text(&second), "b");
    assert_eq!(screen_text(&scanner.pieces_up_to_a_message()), "c");
    assert!(scanner.pieces_up_to_a_message().is_empty());
}

#[test]
fn other_sequences_stay_on_the_screen() {
    let text = "\x1b]2;title\x07\x1b[31mred\x1b]8;;https://example.com\x1b\\link";
    assert_eq!(screen_text(&split(text)), text);
}

#[test]
fn a_command_in_progress_is_read_with_its_kind() {
    let expected = [
        ("4;1;42", Some((ProgressKind::Normal, Some(42)))),
        ("4;2;250", Some((ProgressKind::Failed, Some(100)))),
        ("4;3", Some((ProgressKind::Unmeasured, None))),
        ("4;4;10", Some((ProgressKind::Paused, Some(10)))),
        ("4;1;-1", Some((ProgressKind::Normal, None))),
        ("4;0", None),
    ];
    for (code, progress) in expected {
        let progress = progress.map(|(kind, percentage)| Progress {
            kind,
            percentage: percentage.map(Percentage::limited),
        });
        let report = ProgressReport {
            code: code.into(),
            progress,
        };
        assert_eq!(
            standard_messages(&format!("\x1b]9;{code}\x07")),
            [StandardMessage::Progress(report)]
        );
    }
    assert!(standard_messages("\x1b]9;a notification\x07").is_empty());
}

#[test]
fn folders_and_prompt_marks_are_read() {
    let text = "\x1b]7;file://laptop/Users/me/a%20b\x07\x1b]133;A;click_events=1\x1b\\\
                \x1b]133;B\x07\x1b]133;C;cmdline_url=ls%20-l\x07\x1b]133;D;3\x07\x1b]133;D\x07\
                \x1b]7;https://example.com\x07\x1b]133;Z\x07";
    assert_eq!(
        standard_messages(text),
        [
            StandardMessage::Folder(path_from_fish("/Users/me/a b")),
            StandardMessage::CommandStarted(Some("ls -l".into())),
            StandardMessage::CommandFinished(Some(ExitStatus(3))),
            StandardMessage::CommandFinished(None),
        ]
    );
}

#[test]
fn an_endless_message_is_shown_instead_of_being_kept() {
    let mut scanner = Scanner::new(SECRET.into());
    let mut shown = scanner.split(b"\x1b]2;").len();
    let part = vec![b'x'; 1_000_000];
    for _ in 0..5 {
        shown += scanner.split(&part).len();
    }
    assert!(shown > 0);
}

#[test]
fn a_message_cut_off_after_a_lot_of_text_is_still_read() {
    let text = "x".repeat(5_000_000);
    let mut scanner = Scanner::new(SECRET.into());
    let before = scanner.split(format!("{text}\x1b]9278;s3cret;rea").as_bytes());
    assert_eq!(before, [StreamPiece::Screen(text.into_bytes())]);

    let after = scanner.split(b"dy\x07after");
    assert_eq!(secrets_of_messages(&after), [SECRET]);
    assert_eq!(screen_text(&after), "after");
}

fn pieces_with_a_pause_after_each_message(chunks: &[&[u8]]) -> Vec<StreamPiece> {
    let mut scanner = Scanner::new(SECRET.into());
    let mut all = Vec::new();
    for chunk in chunks {
        scanner.add(chunk);
        let new_pieces = std::iter::from_fn(|| Some(scanner.pieces_up_to_a_message()));
        all.extend(new_pieces.take_while(|pieces| !pieces.is_empty()));
    }
    assert!(
        all.iter()
            .all(|pieces| has_only_one_message_at_its_end(pieces))
    );
    all.concat()
}

fn has_only_one_message_at_its_end(pieces: &[StreamPiece]) -> bool {
    let first_message = pieces
        .iter()
        .position(|piece| matches!(piece, StreamPiece::Message(_)));
    first_message.is_none_or(|number| number + 1 == pieces.len())
}

fn joined_screens(pieces: Vec<StreamPiece>) -> Vec<StreamPiece> {
    let mut joined: Vec<StreamPiece> = Vec::new();
    for piece in pieces {
        let last = joined.last_mut();
        if let (Some(StreamPiece::Screen(earlier)), StreamPiece::Screen(later)) = (last, &piece) {
            earlier.extend(later);
            continue;
        }
        joined.push(piece);
    }
    joined
}

#[test]
fn chunks_of_any_size_give_the_same_messages_in_the_same_order() {
    let stream = "one\x1b]9278;s3cret;entered\x07\x1b]9278;s3cret;running;a%20b\x1b\\two\
                  \x1b]9278;wrong;ready\x07\x1b]9;4;1;42\x07three\x1b[1m\x1b]2;title\x1b\\\
                  \x1b]133;D;3\x07\x1b]8;;cut\x1b]9278;s3cret;ready\x07\x1b\x1b]2;t\x18four";
    let whole = pieces_with_a_pause_after_each_message(&[stream.as_bytes()]);
    assert_eq!(secrets_of_messages(&whole).len(), 3);
    for chunk_size in 1..stream.len() {
        let chunks: Vec<_> = stream.as_bytes().chunks(chunk_size).collect();
        let pieces = pieces_with_a_pause_after_each_message(&chunks);
        assert_eq!(joined_screens(pieces), joined_screens(whole.clone()));
    }
}

proptest! {
    #[test]
    fn cutting_the_stream_anywhere_changes_nothing(cut in 0_usize..90) {
        let text = "one\x1b]9278;s3cret;entered\x07two\x1b]9278;s3cret;running\x1b\\three\x1b[1m\x1b]2;t\x07";
        let cut = cut.min(text.len());
        let mut scanner = Scanner::new(SECRET.into());
        let mut pieces = scanner.split(&text.as_bytes()[..cut]);
        pieces.extend(scanner.split(&text.as_bytes()[cut..]));

        let kinds: Vec<_> = pieces
            .iter()
            .filter_map(|piece| match piece {
                StreamPiece::Message(message) => Some(message.kind.clone()),
                _ => None,
            })
            .collect();
        prop_assert_eq!(kinds, ["entered", "running"]);
        prop_assert_eq!(screen_text(&pieces), "onetwothree\x1b[1m\x1b]2;t\x07");
    }
}
