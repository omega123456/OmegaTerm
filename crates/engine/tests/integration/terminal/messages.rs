use std::sync::Arc;

use alacritty_terminal::index::Line;
use omegaterm_engine::contract::activity::ExitStatus;
use omegaterm_engine::contract::agents::{Percentage, Progress, ProgressKind};
use omegaterm_engine::contract::colours::ColourPalette;
use omegaterm_engine::contract::snapshot::PaneSize;
use omegaterm_engine::shells::posix_paths::path_from_fish;
use omegaterm_engine::terminal::emulator::{Emulator, EmulatorSetup};
use omegaterm_engine::terminal::messages::{
    Message, ProgressReport, Scanner, StandardMessage, StreamPiece,
};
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

#[test]
fn a_receipt_confirms_only_one_prompt_of_the_shell_that_announced_it() {
    let mut scanner = Scanner::new(SECRET.into());
    let confirmed = Message {
        secret: SECRET.into(),
        kind: "confirmed".into(),
        body: "ready;0;/;".into(),
    };
    let receipt = b"\x1b]9278;receipt-token;receipt\x07";
    assert!(scanner.split(receipt).is_empty());
    scanner.expect_prompt("receipt-token", confirmed.clone());
    for forged in [
        "\x1b]9278;other;receipt\x07",
        "\x1b]9278;receipt-token;ready\x07",
        "\x1b]9278;receipt-token;receipt\x18",
        "\x1b]9278;s3cret;confirmed;ready;0;/;\x07",
    ] {
        assert!(scanner.split(forged.as_bytes()).is_empty());
    }
    let (beginning, end) = receipt.split_at(receipt.len() - 1);
    assert!(scanner.split(beginning).is_empty());
    assert_eq!(
        scanner.split(end),
        [StreamPiece::Message(confirmed.clone())]
    );
    assert!(scanner.split(b"$").is_empty());
    assert_eq!(
        scanner.split(b" output"),
        [StreamPiece::Screen(b"output".to_vec())]
    );
    assert!(scanner.split(receipt).is_empty());
    scanner.expect_prompt("receipt-token", confirmed);
    scanner.stop_accepting(SECRET);
    assert!(scanner.split(receipt).is_empty());
    assert_eq!(scanner.split(b"$ "), [StreamPiece::Screen(b"$ ".to_vec())]);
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
            StandardMessage::PromptStarted,
            StandardMessage::CommandStarted(Some("ls -l".into())),
            StandardMessage::CommandFinished(Some(ExitStatus(3))),
            StandardMessage::CommandFinished(None),
        ]
    );
}

fn endless_title() -> Vec<u8> {
    let mut title = b"\x1b]2;".to_vec();
    title.resize(5_000_000, b'x');
    title
}

#[test]
fn an_endless_sequence_never_reaches_the_screen() {
    let title = endless_title();
    for chunk_size in [title.len(), 1_000_000, 65_536] {
        let mut scanner = Scanner::new(SECRET.into());
        let pieces: Vec<_> = title
            .chunks(chunk_size)
            .flat_map(|chunk| scanner.split(chunk))
            .collect();
        assert_eq!(pieces.len(), 0, "in chunks of {chunk_size} bytes");
    }
}

#[test]
fn output_after_an_endless_sequence_is_read_as_usual() {
    let title = endless_title();
    let ends: [&[&str]; 6] = [
        &["\x07"],
        &["\x1b\\"],
        &["\x1b", "\\"],
        &["x", "\x1b", "\\"],
        &["\x18"],
        &["\x1a"],
    ];
    for end in ends {
        let mut scanner = Scanner::new(SECRET.into());
        scanner.split(&title);
        let mut pieces: Vec<_> = end
            .iter()
            .flat_map(|part| scanner.split(part.as_bytes()))
            .collect();
        pieces.extend(scanner.split(b"after\x1b]9278;s3cret;ready\x07"));
        assert!(screen_text(&pieces) == "after", "after the end {end:?}");
        assert_eq!(secrets_of_messages(&pieces), [SECRET]);
    }
}

#[test]
fn a_sequence_that_interrupts_an_endless_one_is_kept() {
    let mut scanner = Scanner::new(SECRET.into());
    scanner.split(&endless_title());
    let mut pieces = scanner.split(b"\x1b");
    pieces.extend(scanner.split(b"[31mred\x1b]9278;s3cret;ready\x07"));
    assert_eq!(screen_text(&pieces), "\x1b[31mred");
    assert_eq!(secrets_of_messages(&pieces), [SECRET]);
}

#[test]
fn a_complete_sequence_is_as_limited_as_one_that_arrives_in_parts() {
    let own_message = format!("\x1b]9278;s3cret;{}\x07after", "x".repeat(5_000_000));
    assert!(split(&own_message) == [StreamPiece::Screen(b"after".to_vec())]);
}

#[test]
fn only_short_sequences_reach_the_screen() {
    let sequence_with_length = |length: usize| {
        let start = "\x1b]8;;https://example.com/";
        let end = "\x1b\\";
        format!(
            "{start}{}{end}",
            "x".repeat(length - start.len() - end.len())
        )
    };
    let longest = sequence_with_length(8_192);
    let too_long = sequence_with_length(8_193);
    assert_eq!(
        screen_text(&split(&format!("{longest}link"))),
        format!("{longest}link")
    );
    assert_eq!(
        screen_text(&split(&format!("{too_long}link"))),
        "\x1b]8;;\x1b\\link"
    );
}

#[test]
fn long_messages_are_read_although_long_titles_are_dropped() {
    let long_text = "x".repeat(100_000);
    let title = format!("\x1b]2;{long_text}\x07");
    let own = format!("\x1b]9278;s3cret;running;{long_text}\x07");
    let command = format!("\x1b]133;C;cmdline_url={long_text}\x07");
    let pieces = split(&format!("a{title}b{own}c{command}d"));
    assert_eq!(screen_text(&pieces), "abcd");
    assert_eq!(secrets_of_messages(&pieces), [SECRET]);
    assert_eq!(
        standard_messages(&command),
        [StandardMessage::CommandStarted(Some(long_text))]
    );
}

struct ScreenAfterStream {
    emulator: Emulator,
    title: Option<String>,
}

impl ScreenAfterStream {
    fn of(stream: &[u8]) -> Self {
        let mut screen = Self {
            emulator: Emulator::new(EmulatorSetup {
                size: PaneSize {
                    columns: 40,
                    rows: 5,
                },
                scrollback_lines: 0,
                palette: Arc::new(ColourPalette::default()),
            }),
            title: None,
        };
        for piece in Scanner::new(SECRET.into()).split(stream) {
            screen.show_piece(&piece);
        }
        screen
    }

    fn show_piece(&mut self, piece: &StreamPiece) {
        if let StreamPiece::Screen(bytes) = piece {
            self.show_unscanned(bytes);
        }
    }

    fn show_unscanned(&mut self, bytes: &[u8]) {
        let new_title = self.emulator.show(bytes).title;
        self.title = new_title.or_else(|| self.title.take());
    }

    fn address_of_link_under(&self, character: char) -> Option<String> {
        let mut cells = self.emulator.term().grid().display_iter();
        let cell = cells.find(|cell| cell.c == character)?;
        cell.hyperlink().map(|link| link.uri().to_owned())
    }
}

#[test]
fn no_sequence_starts_behind_the_back_of_the_scanner() {
    let before: [(&[u8], Option<&str>); 2] = [(b"", None), (b"\x1b]2;open", Some("open"))];
    let between_escape_and_bracket: [&[u8]; 8] = [
        b"\0",
        b"\n",
        b"\x7f",
        b"\x80",
        "é".as_bytes(),
        b"\x1b\0",
        b"\0\x1b\0",
        b"\x1b\x1b]9278;wrong;ready\x07",
    ];
    for (start, expected_title) in before {
        for between in between_escape_and_bracket {
            let stream = [start, b"\x1b", between, b"]2;hidden\x07"].concat();
            let title = ScreenAfterStream::of(&stream).title;
            assert_eq!(title.as_deref(), expected_title, "after {between:?}");
        }
    }
    assert_eq!(
        ScreenAfterStream::of(b"\x1b\x1b]2;shown\x07")
            .title
            .as_deref(),
        Some("shown")
    );
}

#[test]
fn text_after_an_interrupted_sequence_is_shown() {
    let interruptions: [&[u8]; 5] = [
        b"\x1b\0",
        "\x1bé".as_bytes(),
        b"\x1b\x80",
        b"\x1b]9278;s3cret;ready\x07",
        b"\x1b]9278;wrong;ready\x07",
    ];
    let text = vec![b'x'; 3_000_000];
    for interruption in interruptions {
        let stream = [b"\x1b]2;a", interruption, &text, b"\x07"].concat();
        let screen = ScreenAfterStream::of(&stream);
        assert_eq!(screen.title.as_deref(), Some("a"), "{interruption:?}");
        assert_eq!(screen.emulator.row_text(Line(3)), "x".repeat(40));
    }
}

#[test]
fn a_dropped_link_closes_the_link_before_it() {
    for length in [10_000, 5_000_000] {
        let long_address = "x".repeat(length);
        let stream = format!(
            "\x1b]8;;https://example.com\x1b\\A\x1b]8;;https://example.com/{long_address}\x1b\\B"
        );
        let screen = ScreenAfterStream::of(stream.as_bytes());
        let first_address = screen.address_of_link_under('A');
        assert_eq!(first_address.as_deref(), Some("https://example.com"));
        assert_eq!(screen.address_of_link_under('B'), None, "{length} bytes");
    }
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

const UNUSUAL_PARTS: [&[u8]; 14] = [
    b"\x1b",
    b"]2;title",
    b"\x1b]2;title",
    b"\x1b]9278;wrong;ready",
    b"\x1b]9278;s3cret;ready",
    b"\\",
    b"\x07",
    b"\x18",
    b"\x1a",
    b"\0",
    b"\x9d",
    "é".as_bytes(),
    b"\x1b[1m",
    b"\x1bP1$q",
];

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

    #[test]
    fn unusual_streams_mean_the_same_wherever_they_are_cut(
        parts in prop::collection::vec(prop::sample::select(UNUSUAL_PARTS.as_slice()), 1..12),
        cut in any::<prop::sample::Index>(),
    ) {
        let stream = parts.concat();
        let (begin, end) = stream.split_at(cut.index(stream.len() + 1));
        let mut scanner = Scanner::new(SECRET.into());
        let mut pieces = scanner.split(begin);
        pieces.extend(scanner.split(end));

        let whole = Scanner::new(SECRET.into()).split(&stream);
        prop_assert_eq!(joined_screens(pieces), joined_screens(whole));
    }

    #[test]
    fn no_unusual_stream_leaves_a_sequence_open_that_swallows_the_text_after_it(
        parts in prop::collection::vec(prop::sample::select(UNUSUAL_PARTS.as_slice()), 1..12),
    ) {
        let mut screen = ScreenAfterStream::of(&parts.concat());
        screen.show_unscanned(b"swallowed\x07");
        let title = screen.title.unwrap_or_default();
        prop_assert!(!title.contains("swallowed"), "{title:?}");
    }
}
