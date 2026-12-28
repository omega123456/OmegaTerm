use alacritty_terminal::Term;
use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::grid::{Dimensions, Row};
use alacritty_terminal::index::Line;
use alacritty_terminal::term::cell::Cell;
use alacritty_terminal::term::color::COUNT;
use alacritty_terminal::term::{Config, Osc52};
use alacritty_terminal::vte::ansi::{Handler, Processor, Rgb};
use crossbeam_channel::{Receiver, Sender, unbounded};
use omegaterm_engine::terminal::guarded_screen::GuardedScreen;

const SEQUENCES: [&str; 67] = [
    "one two three\r\nfour five six\r\nseven eight nine",
    "e\u{301} 日本 é 👨\u{200d}👩",
    "\x1b]2;title\x07",
    "\x1b[22t\x1b]2;other\x07\x1b[23t",
    "\x1b[4 q",
    "\x1b]50;CursorShape=1\x07",
    "\x1b[3;5Ha",
    "\x1b[2db",
    "\x1b[7Gc",
    "\x1b[3D\x1b[2@",
    "\x1b[Ad",
    "\x1b[2Be",
    "\x1b[3Cf",
    "\x1b[5Dg",
    "\x1b[2Eh",
    "\x1b[2Fi",
    "\x1b[c\x1b[>c",
    "\x1b[5n\x1b[6n",
    "\tj",
    "\x08k",
    "\rl",
    "\nm",
    "\x1bEn",
    "\x07",
    "\x1a",
    "o\x1b[5b",
    "\x1b[6G\x1bH\r\tp",
    "\x1b[S",
    "\x1b[2T",
    "\x1b[2;1H\x1b[2L",
    "\x1b[Mq",
    "\x1b[2;1Htext\x1b[1G\x1b[2X",
    "\x1b[2P",
    "\x1b[15G\x1b[Zr",
    "\x1b[Is",
    "\x1b[2;2H\x1b7\x1b[4;4H\x1b8t",
    "\x1b[3;3H\x1b[s\x1b[5;5H\x1b[uu",
    "\x1b[K",
    "words\x1b[1K",
    "words\x1b[J",
    "words\x1b[1J",
    "\x1b[3g\r\tv",
    "\x1b[?5W\r\tw",
    "\x1b[Hfirst\x1bM",
    "\x1b[1;3;4;31;48;5;20;58;5;3mstyled\x1b[0m",
    "\x1b[4h\x1b[1;1Hinserted\x1b[4$p\x1b[4l",
    "\x1b[?2004h\x1b[?2004$p",
    "\x1b[?2004l",
    "\x1b[?1049hother screen",
    "\x1b[?1049l",
    "\x1b[2;4r\x1b[4;1H\n\nx\x1b[r",
    "\x1b=",
    "\x1b>",
    "\x1b)0\x0eqqq\x0fqqq",
    "\x1b]4;1;#123456\x07\x1b]4;1;?\x1b\\",
    "\x1b]104;1\x07",
    "\x1b]11;?\x07",
    "\x1b]52;c;aGk=\x07",
    "\x1b]52;c;?\x07",
    "\x1b[14t\x1b[18t",
    "\x1b]8;id=one;https://example.com\x1b\\link\x1b]8;;\x1b\\",
    "\x1b[>1u\x1b[?u",
    "\x1b[=2;2u\x1b[?u",
    "\x1b[<1u\x1b[?u",
    "\x1b[?2026hupdate\x1b[?2026l",
    "\x1b#8",
    "\x1bc",
];
const SEQUENCES_WITHOUT_EFFECT: [&str; 4] = [
    "\x1b]22;pointer\x07",
    "\x1b[>4;1m",
    "\x1b[?4m",
    "\x1b[1;1 k",
];

struct Size;

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.screen_lines()
    }

    fn screen_lines(&self) -> usize {
        5
    }

    fn columns(&self) -> usize {
        20
    }
}

struct EventRecorder(Sender<Event>);

impl EventListener for EventRecorder {
    fn send_event(&self, event: Event) {
        let _ = self.0.send(event);
    }
}

fn description(event: Event) -> String {
    match event {
        Event::ColorRequest(_, reply) => reply(Rgb { r: 1, g: 2, b: 3 }),
        Event::ClipboardLoad(_, reply) => reply("clipboard"),
        Event::TextAreaSizeRequest(reply) => reply(WindowSize {
            num_lines: 5,
            num_cols: 20,
            cell_width: 7,
            cell_height: 14,
        }),
        other => format!("{other:?}"),
    }
}

struct Terminal {
    term: Term<EventRecorder>,
    processor: Processor,
    events: Receiver<Event>,
}

impl Terminal {
    fn new() -> Self {
        let (sender, events) = unbounded();
        let settings = Config {
            scrolling_history: 50,
            kitty_keyboard: true,
            osc52: Osc52::CopyPaste,
            ..Config::default()
        };
        Self {
            term: Term::new(settings, &Size, EventRecorder(sender)),
            processor: Processor::new(),
            events,
        }
    }

    fn show(&mut self, text: &str) {
        self.processor.advance(&mut self.term, text.as_bytes());
    }

    fn show_guarded(&mut self, text: &str) {
        let mut screen = GuardedScreen::new(&mut self.term);
        self.processor.advance(&mut screen, text.as_bytes());
    }

    fn rows(&self) -> Vec<&Row<Cell>> {
        let last_line = self.term.bottommost_line().0;
        (self.term.topmost_line().0..=last_line)
            .map(|line| &self.term.grid()[Line(line)])
            .collect()
    }

    fn events(&self) -> Vec<String> {
        self.events.try_iter().map(description).collect()
    }

    fn assert_same_as(&self, other: &Self, sequence: &str) {
        assert_eq!(self.events(), other.events(), "after {sequence:?}");
        assert_eq!(self.term.mode(), other.term.mode(), "after {sequence:?}");
        assert_eq!(
            self.term.cursor_style(),
            other.term.cursor_style(),
            "after {sequence:?}"
        );
        assert_eq!(
            self.term.grid().cursor,
            other.term.grid().cursor,
            "after {sequence:?}"
        );
        assert_eq!(self.rows(), other.rows(), "after {sequence:?}");
        let has_same_colours =
            (0..COUNT).all(|number| self.term.colors()[number] == other.term.colors()[number]);
        assert!(has_same_colours, "other colours after {sequence:?}");
    }
}

#[test]
fn the_guard_changes_nothing_about_usual_output() {
    let mut bare = Terminal::new();
    let mut guarded = Terminal::new();
    for sequence in SEQUENCES.into_iter().chain(SEQUENCES_WITHOUT_EFFECT) {
        bare.show(sequence);
        guarded.show_guarded(sequence);
        guarded.assert_same_as(&bare, sequence);
    }
}

#[test]
fn a_new_line_is_passed_on_although_the_parser_never_asks_for_it() {
    let mut bare = Terminal::new();
    let mut guarded = Terminal::new();
    bare.show("text");
    guarded.show("text");
    bare.term.newline();
    GuardedScreen::new(&mut guarded.term).newline();
    guarded.assert_same_as(&bare, "a new line");
}
