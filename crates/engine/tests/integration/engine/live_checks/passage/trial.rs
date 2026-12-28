use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use alacritty_terminal::vte::{Parser, Perform};
use crossbeam_channel::{Receiver, RecvError, after, never, select, unbounded};
use omegaterm_engine::contract::activity::ExitStatus;
use omegaterm_engine::contract::snapshot::PaneSize;
use omegaterm_engine::folders::BundledFolders;
use omegaterm_engine::shells::environment::describe_terminal;
use omegaterm_engine::shells::secret::new_secret;
use omegaterm_engine::terminal::emulator::{Emulator, EmulatorSetup};
use omegaterm_engine::terminal::messages::{Message, Scanner, StreamPiece};
use omegaterm_engine::terminal::pseudo_terminal::{PseudoTerminal, TerminalOutput};
use portable_pty::CommandBuilder;

use super::differences::{Differences, Typed};

const BEGIN_MARK: &str = "omegaterm-begin";
const END_MARK: &str = "omegaterm-end";
const ENTER: u8 = b'\r';
const CONTROL_C: u8 = 0x03;
const PRINTABLE: std::ops::RangeInclusive<u8> = b' '..=b'~';
const LINE_LENGTHS: [usize; 16] = [
    1000, 1, 1000, 79, 1000, 80, 1000, 81, 1000, 255, 1000, 256, 1000, 1000, 1000, 1000,
];
const STEP_BETWEEN_LINES: usize = 7;
const TEXT_THAT_SHOWS_AN_ECHO: &str = "ABCDEFGHIJKLM";
const QUESTION_START: &str = "\x0ef";
const QUESTION_PART: &str =
    "%2Fhome%2Fme%2Fa%20b%0A~/ABCDEFGHIJKLMNOPQRSTUVWXYZ_abcdefghijklmnopqrstuvwxyz-0123456789.";
const QUESTION_PARTS: usize = 5;
const QUESTION_END: &str = ";";
const HEX_BASE: u32 = 16;
const LINE_CONTROLS: [u8; 3] = [b'\r', b'\n', 0x08];

pub struct Route {
    pub arguments: Vec<String>,
    pub script: fn(&str) -> String,
    pub patience: Patience,
    pub person: Person,
}

#[derive(Clone, Copy, Debug)]
pub struct Patience {
    pub login: Option<Duration>,
    pub answer: Duration,
}

pub struct Person {
    pub typed: Receiver<Vec<u8>>,
    pub show: fn(&str),
}

impl Person {
    pub fn nobody() -> Self {
        Self {
            typed: never(),
            show: |_| {},
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Interruption {
    Ended(ExitStatus),
    NothingCame,
    StoppedByThePerson,
}

impl fmt::Display for Interruption {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ended(status) => write!(formatter, "it ended with status {}", status.0),
            Self::NothingCame => formatter.write_str("nothing came back for too long"),
            Self::StoppedByThePerson => formatter.write_str("it was stopped with Ctrl+C"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
enum Step {
    #[default]
    NotBegun,
    Announced,
    ReadsKeys,
    Finished,
}

#[derive(Default)]
struct Report {
    step: Step,
    lines: Vec<Vec<u8>>,
    question: Vec<u8>,
    screen: String,
}

struct Trial {
    terminal: PseudoTerminal,
    outputs: Receiver<TerminalOutput>,
    scanner: Scanner,
    emulator: Emulator,
    parser: Parser,
    person: Person,
    report: Report,
}

pub fn script(secret: &str) -> String {
    let start = format!("\x1b]9278\\;{secret}\\;");
    let as_hex = "od -An -v -tx1|tr -dc 0-9a-f";
    [
        "stty -echo;set -f;IFS=".into(),
        format!("printf {start}there\x07"),
        format!("while read -r line&&case $line in *{BEGIN_MARK}) false;;esac;do :;done"),
        format!("while read -r line&&case $line in {END_MARK}) false;;esac;do printf {start}line\\;;printf %s $line|{as_hex};printf \x07;done"),
        "stty raw min 0 time 20".into(),
        format!("printf {start}raw\x07"),
        format!("printf {start}question\\;"),
        format!("while keys=$(dd bs=4096 count=1 2>/dev/null|{as_hex});printf %s $keys;case $keys in *3b) false;;?*) :;;*) false;;esac;do :;done"),
        "printf \x07".into(),
    ]
    .join(";")
}

pub fn run(route: Route) -> Result<Vec<String>, Interruption> {
    let patience = route.patience;
    let mut trial = Trial::start(route);
    trial.wait_for(Step::Announced, patience.login)?;
    let finished = trial.type_everything(patience.answer);
    let mut differences = trial.report.differences();
    if let Err(interruption) = finished {
        differences.push(format!("the trial stopped early, because {interruption}"));
    }
    Ok(differences)
}

pub fn passed_text() -> String {
    format!(
        "{} lines with {} characters and a question with {} characters arrived unchanged, \
         and nothing was echoed",
        LINE_LENGTHS.len(),
        LINE_LENGTHS.iter().sum::<usize>(),
        question().len()
    )
}

impl Trial {
    fn start(route: Route) -> Self {
        let bundled = BundledFolders::of_current_program().unwrap();
        bundled.make_runtime_libraries_findable().unwrap();
        let secret = new_secret().unwrap();
        let mut command =
            CommandBuilder::from_argv(route.arguments.iter().map(Into::into).collect());
        command.arg((route.script)(&secret));
        describe_terminal(&mut command);
        let (sender, outputs) = unbounded();
        let send_output = Arc::new(move |output| {
            let _ = sender.send(output);
        });
        let size = PaneSize::default();
        Self {
            terminal: PseudoTerminal::start(command, size, send_output).unwrap(),
            outputs,
            scanner: Scanner::new(secret),
            emulator: Emulator::new(EmulatorSetup {
                size,
                scrollback_lines: 0,
                palette: Arc::default(),
            }),
            parser: Parser::new(),
            person: route.person,
            report: Report::default(),
        }
    }

    fn type_everything(&mut self, longest_silence: Duration) -> Result<(), Interruption> {
        self.terminal.type_in(typed_lines());
        self.wait_for(Step::ReadsKeys, Some(longest_silence))?;
        self.terminal.type_in(question());
        self.wait_for(Step::Finished, Some(longest_silence))
    }

    fn wait_for(&mut self, step: Step, silence: Option<Duration>) -> Result<(), Interruption> {
        while self.report.step < step {
            let silence_is_too_long = silence.map_or_else(never, after);
            select! {
                recv(self.outputs) -> output => self.take_output(output)?,
                recv(self.person.typed) -> keys => self.take_keys(keys)?,
                recv(silence_is_too_long) -> _ => return Err(Interruption::NothingCame),
            }
        }
        Ok(())
    }

    fn take_keys(&self, keys: Result<Vec<u8>, RecvError>) -> Result<(), Interruption> {
        let keys = keys.map_err(|_| Interruption::StoppedByThePerson)?;
        if keys.contains(&CONTROL_C) {
            return Err(Interruption::StoppedByThePerson);
        }
        if self.report.step == Step::NotBegun {
            self.terminal.type_in(keys);
        }
        Ok(())
    }

    fn take_output(
        &mut self,
        output: Result<TerminalOutput, RecvError>,
    ) -> Result<(), Interruption> {
        match output {
            Ok(TerminalOutput::Bytes(bytes)) => self.take_bytes(&bytes),
            Ok(TerminalOutput::Ended(end)) => return Err(Interruption::Ended(end.exit_status)),
            Err(_) => return Err(Interruption::NothingCame),
        }
        Ok(())
    }

    fn take_bytes(&mut self, bytes: &[u8]) {
        for piece in self.scanner.split(bytes) {
            match piece {
                StreamPiece::Screen(bytes) => self.take_screen(&bytes),
                StreamPiece::Message(message) => self.report.take(&message),
                StreamPiece::Standard(_) => (),
            }
        }
    }

    fn take_screen(&mut self, bytes: &[u8]) {
        self.terminal.reply(self.emulator.show(bytes).replies);
        let mut text = ScreenText::default();
        self.parser.advance(&mut text, bytes);
        if self.report.step == Step::NotBegun {
            (self.person.show)(&text.0);
            return;
        }
        self.report.screen.push_str(&text.0);
    }
}

impl Report {
    fn take(&mut self, message: &Message) {
        match message.kind.as_str() {
            "there" => self.step = Step::Announced,
            "line" => self.lines.push(bytes_from_hex(&message.body)),
            "raw" => self.step = Step::ReadsKeys,
            "question" => {
                self.question = bytes_from_hex(&message.body);
                self.step = Step::Finished;
            }
            _ => {}
        }
    }

    fn differences(&self) -> Vec<String> {
        let mut differences = Differences::default();
        let screen: String = self.screen.split(['\r', '\n']).collect();
        if screen.contains(TEXT_THAT_SHOWS_AN_ECHO) {
            differences.note_echo();
        }
        differences.compare_lines(&lines(), &self.lines);
        if self.step == Step::Finished {
            let typed = Typed {
                place: "the question",
                text: &question(),
            };
            differences.compare(typed, &self.question);
        }
        differences.into_texts()
    }
}

#[derive(Default)]
struct ScreenText(String);

impl Perform for ScreenText {
    fn print(&mut self, character: char) {
        self.0.push(character);
    }

    fn execute(&mut self, byte: u8) {
        self.0
            .extend(LINE_CONTROLS.contains(&byte).then_some(char::from(byte)));
    }
}

fn lines() -> Vec<Vec<u8>> {
    let line = |(number, length): (usize, &usize)| {
        let characters = PRINTABLE.cycle().skip(number * STEP_BETWEEN_LINES);
        characters.take(*length).collect()
    };
    LINE_LENGTHS.iter().enumerate().map(line).collect()
}

fn typed_lines() -> Vec<u8> {
    let marked = [
        vec![BEGIN_MARK.as_bytes().to_vec()],
        lines(),
        vec![END_MARK.as_bytes().to_vec()],
    ];
    let mut typed = marked.concat().join(&ENTER);
    typed.push(ENTER);
    typed
}

fn question() -> Vec<u8> {
    [
        QUESTION_START,
        &QUESTION_PART.repeat(QUESTION_PARTS),
        QUESTION_END,
    ]
    .concat()
    .into_bytes()
}

fn bytes_from_hex(text: &str) -> Vec<u8> {
    text.as_bytes()
        .chunks(2)
        .filter_map(|digits| std::str::from_utf8(digits).ok())
        .filter_map(|digits| u8::from_str_radix(digits, HEX_BASE).ok())
        .collect()
}
