use std::sync::Arc;

use omegaterm_engine::command_line::painted_command::{CommandStart, DrawnCommand};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::ColourPalette;
use omegaterm_engine::contract::snapshot::PaneSize;
use omegaterm_engine::terminal::colour_marks::mark_of;
use omegaterm_engine::terminal::emulator::{Emulator, EmulatorSetup};

fn colour(role: ColourRole) -> String {
    let mark = mark_of(role);
    format!("\x1b[38;2;{};{};{}m", mark.red, mark.green, mark.blue)
}

fn drawn(text: &str, start: Option<CommandStart>) -> DrawnCommand {
    let mut emulator = Emulator::new(EmulatorSetup {
        size: PaneSize {
            columns: 20,
            rows: 5,
        },
        scrollback_lines: 0,
        palette: Arc::new(ColourPalette::default()),
    });
    emulator.show(text.as_bytes());
    DrawnCommand {
        rows: emulator.rows(0..5),
        start,
    }
}

const AFTER_PROMPT: Option<CommandStart> = Some(CommandStart { row: 1, column: 0 });

#[test]
fn a_command_keeps_the_colours_it_was_typed_with() {
    let command = colour(ColourRole::FishColorCommand);
    let quote = colour(ColourRole::FishColorQuote);
    let suggestion = colour(ColourRole::FishColorAutosuggestion);
    let screen = format!("~ main\r\n{command}echo\x1b[0m {quote}'a'{suggestion} more");

    let painted = drawn(&screen, AFTER_PROMPT).paint("echo 'a'");
    let code = |sequence: &str| sequence.replace("\x1b[", "\x1b[0;");
    assert_eq!(
        painted,
        format!("{}echo\x1b[0m {}'a'\x1b[0m", code(&command), code(&quote))
    );
}

#[test]
fn indented_and_wrapped_lines_match_their_text() {
    let command = colour(ColourRole::FishColorCommand);
    let screen = format!("~\r\nbegin\r\n    {command}echo xxxxxxxxxxxxx日本");
    let painted = drawn(&screen, AFTER_PROMPT).paint("begin\necho xxxxxxxxxxxxx日本");
    let code = command.replace("\x1b[", "\x1b[0;");
    assert_eq!(
        painted,
        format!("begin\r\n{code}echo xxxxxxxxxxxxx日本\x1b[0m")
    );
}

#[test]
fn the_visible_end_of_a_very_long_command_is_coloured() {
    let command = colour(ColourRole::FishColorParam);
    let suggestion = colour(ColourRole::FishColorAutosuggestion);
    let screen = format!("{command}visible end{suggestion} suggested");
    let painted = drawn(&screen, None).paint("hidden start visible end");
    assert!(painted.starts_with("hidden start"));
    assert!(painted.contains("visible"));
    assert!(!painted.contains("suggested"));
}

#[test]
fn control_characters_are_never_painted() {
    let painted = drawn("", AFTER_PROMPT).paint("a\tb\x07c");
    assert_eq!(painted, "a    b c");
}
