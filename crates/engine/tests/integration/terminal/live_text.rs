use std::sync::Arc;

use omegaterm_engine::contract::colours::ColourPalette;
use omegaterm_engine::contract::snapshot::PaneSize;
use omegaterm_engine::terminal::emulator::{Emulator, EmulatorSetup};
use omegaterm_engine::terminal::live_text::LiveText;

const SIZE: PaneSize = PaneSize {
    columns: 20,
    rows: 3,
};
const NARROWER: PaneSize = PaneSize {
    columns: 4,
    rows: 3,
};
const LOWER: PaneSize = PaneSize {
    columns: 4,
    rows: 2,
};

struct ReadScreen {
    emulator: Emulator,
    live_text: LiveText,
}

impl ReadScreen {
    fn showing(text: &str) -> Self {
        let mut emulator = Emulator::new(EmulatorSetup {
            size: SIZE,
            scrollback_lines: 50,
            palette: Arc::new(ColourPalette::default()),
        });
        emulator.show(text.as_bytes());
        Self {
            emulator,
            live_text: LiveText::default(),
        }
    }

    fn lines(&mut self) -> Vec<String> {
        self.live_text.of(&self.emulator).lines.clone()
    }

    fn lines_after(&mut self, change: impl FnOnce(&mut Emulator)) -> Vec<String> {
        change(&mut self.emulator);
        self.lines()
    }

    fn lines_after_output(&mut self, output: &str) -> Vec<String> {
        self.lines_after(|emulator| {
            emulator.show(output.as_bytes());
        })
    }
}

#[test]
fn an_unchanged_screen_gives_the_same_text_again() {
    let mut screen = ReadScreen::showing("ready");
    let first = screen.live_text.of(&screen.emulator);
    let again = screen.live_text.of(&screen.emulator);
    assert_eq!(first.lines, ["ready", "", ""]);
    assert!(Arc::ptr_eq(&first, &again));
}

#[test]
fn every_change_of_the_screen_gives_new_text() {
    let mut screen = ReadScreen::showing("one");
    assert_eq!(screen.lines(), ["one", "", ""]);

    let scrolled = screen.lines_after_output("\r\ntwo\r\nthree\r\nfour");
    assert_eq!(scrolled, ["two", "three", "four"]);
    let other_screen = screen.lines_after_output("\x1b[?1049h\x1b[Hmenu");
    assert_eq!(other_screen, ["menu", "", ""]);
    let back = screen.lines_after_output("\x1b[?1049l");
    assert_eq!(back, ["two", "three", "four"]);
    let narrower = screen.lines_after(|emulator| emulator.resize(NARROWER));
    assert_eq!(narrower, ["thre", "e", "four"]);
    let lower = screen.lines_after(|emulator| emulator.resize(LOWER));
    assert_eq!(lower, ["e", "four"]);
    let without_history = screen.lines_after(|emulator| emulator.keep_scrollback_lines(0));
    assert_eq!(without_history, ["e", "four"]);
    let cleared = screen.lines_after_output("\x1b[2J\x1b[3J\x1b[H");
    assert_eq!(cleared, ["", ""]);
}

#[test]
fn a_held_back_update_gives_new_text_when_it_is_finished() {
    let mut screen = ReadScreen::showing("");
    let unfinished = screen.lines_after_output("\x1b[?2026hhalf");
    assert_eq!(unfinished, ["", "", ""]);
    let finished = screen.lines_after(|emulator| {
        emulator.finish_update();
    });
    assert_eq!(finished, ["half", "", ""]);
}
