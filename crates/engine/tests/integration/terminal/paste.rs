use omegaterm_engine::contract::input::{Paste, PasteStyle};
use omegaterm_engine::terminal::paste::{clean_text, for_command_line, for_program};

fn cleaned(text: &str, style: PasteStyle) -> String {
    clean_text(&Paste {
        text: text.into(),
        style,
    })
}

#[test]
fn control_characters_never_reach_a_program() {
    let text = "one\x1b[201~\x03\ttwo\r\nthree\rfour";
    assert_eq!(
        cleaned(text, PasteStyle::KeepLines),
        "one[201~\ttwo\nthree\nfour"
    );
}

#[test]
fn several_lines_become_one_on_request() {
    let text = "echo one\n\n  echo two  \n";
    assert_eq!(cleaned(text, PasteStyle::OneLine), "echo one echo two");
}

#[test]
fn a_program_that_marks_pastes_gets_the_marks() {
    assert_eq!(for_program("a\nb", false), "a\rb");
    assert_eq!(for_program("a\nb", true), "\x1b[200~a\rb\x1b[201~");
}

#[test]
fn a_pasted_command_does_not_run_by_itself() {
    assert_eq!(
        for_command_line("echo one\necho two\n\n"),
        "echo one\necho two"
    );
}
