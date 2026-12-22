use std::time::{Duration, Instant};

use omegaterm_engine::command_line::echo::EchoFilter;
use omegaterm_engine::shells::adapter::EchoEnd;

fn pass(filter: &mut EchoFilter, text: &str) -> String {
    let shown = filter.pass(text.into(), Instant::now());
    String::from_utf8(shown).unwrap()
}

#[test]
fn a_shell_without_hidden_echo_shows_everything() {
    let mut filter = EchoFilter::new(EchoEnd::NeverHidden);
    filter.command_sent();
    assert_eq!(pass(&mut filter, "dir\r\n"), "dir\r\n");
}

#[test]
fn text_is_held_between_the_echo_and_the_first_message() {
    let mut filter = EchoFilter::new(EchoEnd::AtEnteredMessage);
    assert_eq!(pass(&mut filter, "before"), "before");
    filter.command_sent();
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
    filter.command_sent();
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
