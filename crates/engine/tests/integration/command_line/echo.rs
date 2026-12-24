use std::time::{Duration, Instant};

use omegaterm_engine::command_line::echo::{EchoFilter, TypedLine};
use omegaterm_engine::shells::adapter::EchoEnd;

fn pass(filter: &mut EchoFilter, text: &str) -> String {
    let shown = filter.pass(text.into(), Instant::now());
    String::from_utf8(shown).unwrap()
}

#[test]
fn a_shell_without_hidden_echo_shows_everything() {
    let mut filter = EchoFilter::new(EchoEnd::NeverHidden);
    filter.line_sent(b"\x15echo hi\r");
    assert_eq!(pass(&mut filter, "dir\r\n"), "dir\r\n");
}

#[test]
fn text_is_held_between_the_echo_and_the_first_message() {
    let mut filter = EchoFilter::new(EchoEnd::AtEnteredMessage);
    assert_eq!(pass(&mut filter, "before"), "before");
    filter.line_sent(b"\x15echo hi\r");
    assert_eq!(pass(&mut filter, "echo hi\r\n"), "");
    filter.entered(Instant::now());
    assert_eq!(pass(&mut filter, "parse error"), "");
    assert_eq!(filter.release_due(), None);
    assert_eq!(filter.release(), b"parse error");
    assert_eq!(pass(&mut filter, "after"), "after");
}

#[test]
fn the_first_line_break_ends_the_echo_of_bash() {
    let mut filter = EchoFilter::new(EchoEnd::AtFirstLineBreak);
    filter.line_sent(b"\x15echo hi\r");
    assert_eq!(pass(&mut filter, "echo "), "");
    assert!(filter.is_hiding());
    assert_eq!(pass(&mut filter, "hi\r\nhi\r\n"), "");
    let due = filter.release_due().unwrap();
    assert!(due <= Instant::now() + Duration::from_millis(100));
    assert_eq!(filter.release(), b"hi\r\n");
}

#[test]
fn a_cancelled_command_shows_nothing_until_released() {
    let mut filter = EchoFilter::new(EchoEnd::AtFirstLineBreak);
    let now = Instant::now();
    filter.discard_until_released(now);
    assert!(filter.is_discarding());
    assert_eq!(filter.discarding_since(), Some(now));
    assert_eq!(pass(&mut filter, "^C\r\n"), "");
    assert!(filter.release().is_empty());
    assert_eq!(pass(&mut filter, "next"), "next");
}

#[test]
fn an_echo_that_the_shell_breaks_at_the_edge_is_hidden_as_a_whole() {
    let mut filter = EchoFilter::new(EchoEnd::AfterTypedLine);
    filter.line_sent(b"\x15echo a long line\r");
    assert_eq!(pass(&mut filter, "\x1b[6necho a l\r\n \x08"), "");
    assert!(filter.is_hiding());
    assert_eq!(pass(&mut filter, "ong line\r\na long line\r\n"), "");
    assert!(!filter.is_hiding());
    assert!(filter.release_due().is_some());
    assert_eq!(filter.release(), b"a long line\r\n");
}

#[test]
fn output_before_a_further_line_is_kept_until_the_command_runs() {
    let mut filter = EchoFilter::new(EchoEnd::AfterTypedLine);
    filter.line_sent(b"for n in 1; do\r");
    assert_eq!(pass(&mut filter, "for n in 1; do\r\nfrom a job\r\n"), "");
    filter.line_sent(b"done\r");
    assert_eq!(pass(&mut filter, "done\r\noutput\r\n"), "");
    assert_eq!(filter.release(), b"from a job\r\noutput\r\n");

    filter.line_sent(b"first\r");
    pass(&mut filter, "first\r\nkept ");
    filter.line_sent(b"second\r");
    pass(&mut filter, "sec");
    filter.stop_hiding(Instant::now());
    assert_eq!(filter.release(), b"kept sec");
}

#[test]
fn output_after_the_echo_of_a_further_line_is_shown_at_once() {
    let mut filter = EchoFilter::new(EchoEnd::AfterTypedLine);
    filter.line_sent(b"echo two\r");
    let now = Instant::now();
    let shown = |filter: &mut EchoFilter, text: &str| filter.pass_without_holding(text.into(), now);
    assert_eq!(shown(&mut filter, "echo t"), b"");
    assert_eq!(shown(&mut filter, "wo\r\ntwo\r\n"), b"two\r\n");
    assert_eq!(shown(&mut filter, "more"), b"more");
}

#[test]
fn only_a_shell_that_echoes_whole_lines_has_an_echo_to_find() {
    let bash = EchoFilter::new(EchoEnd::AtFirstLineBreak);
    assert_eq!(bash.echoed_line(b"ls\r"), None);
    let dash = EchoFilter::new(EchoEnd::AfterTypedLine);
    let echoed = dash.echoed_line(b"\x15ls\r").unwrap();
    assert_eq!(echoed, TypedLine::new(b"ls"));
    assert_eq!(echoed.end_of_echo(b"^Uls\r\nfile"), Some(6));
    assert_eq!(echoed.end_of_echo(b"file\r\n"), None);
}

#[test]
fn an_echo_that_arrives_in_pieces_is_hidden_as_a_whole() {
    let mut filter = EchoFilter::new(EchoEnd::AfterTypedLine);
    filter.line_sent(b"echo hello");

    for piece in ["echo h", "\r\n", "el", "lo\r", "\nhello\r\n"] {
        assert_eq!(pass(&mut filter, piece), "");
    }

    assert_eq!(filter.release(), b"hello\r\n");
}
