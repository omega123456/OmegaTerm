use std::path::PathBuf;

use url::Url;

use crate::contract::activity::ExitStatus;
use crate::contract::agents::{Percentage, Progress, ProgressKind};

const START: &[u8] = b"\x1b]";
const ESCAPE: u8 = 0x1b;
const BELL: u8 = 0x07;
const CANCEL: u8 = 0x18;
const SUBSTITUTE: u8 = 0x1a;
const STRING_TERMINATOR: &[u8] = b"\x1b\\";
const LONGEST_MESSAGE: usize = 4_000_000;
const SEPARATOR: char = ';';
const HEX_BASE: u32 = 16;
const ESCAPED_BYTE_LENGTH: usize = 3;

const OWN_CODE: &str = "9278";
const FOLDER_CODE: &str = "7";
const PROGRESS_CODE: &str = "9";
const PROMPT_MARK_CODE: &str = "133";
const PROGRESS_KIND: &str = "4";
const COMMAND_STARTED_MARK: &str = "C";
const COMMAND_FINISHED_MARK: &str = "D";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Message {
    pub kind: String,
    pub body: String,
}

impl Message {
    pub fn values(&self) -> Vec<String> {
        self.body
            .split(SEPARATOR)
            .map(|value| decode_percent(value.as_bytes()))
            .collect()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StandardMessage {
    Folder(PathBuf),
    CommandStarted,
    CommandFinished(Option<ExitStatus>),
    Progress(ProgressReport),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProgressReport {
    pub code: String,
    pub progress: Option<Progress>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StreamPiece {
    Screen(Vec<u8>),
    Message(Message),
    Standard(StandardMessage),
}

pub struct Scanner {
    secret: String,
    pending: Vec<u8>,
}

struct Sequence {
    body: std::ops::Range<usize>,
    end: usize,
}

impl Scanner {
    pub const fn new(secret: String) -> Self {
        Self {
            secret,
            pending: Vec::new(),
        }
    }

    pub fn split(&mut self, bytes: &[u8]) -> Vec<StreamPiece> {
        self.pending.extend_from_slice(bytes);
        let mut pieces = Pieces::default();
        while self.take_next(&mut pieces) {}
        pieces.finish()
    }

    fn take_next(&mut self, pieces: &mut Pieces) -> bool {
        let start = sequence_start(&self.pending);
        pieces.add_screen(self.pending.drain(..start).as_slice());
        if !self.pending.starts_with(START) {
            return false;
        }
        let Some(sequence) = complete_sequence(&self.pending) else {
            return self.give_up_on_endless_message(pieces);
        };
        let bytes: Vec<u8> = self.pending.drain(..sequence.end).collect();
        self.add_sequence(&bytes, sequence.body, pieces);
        true
    }

    fn give_up_on_endless_message(&mut self, pieces: &mut Pieces) -> bool {
        if self.pending.len() > LONGEST_MESSAGE {
            pieces.add_screen(&self.pending);
            self.pending.clear();
        }
        false
    }

    fn add_sequence(&self, bytes: &[u8], body: std::ops::Range<usize>, pieces: &mut Pieces) {
        let text = String::from_utf8_lossy(&bytes[body]);
        let (code, content) = text.split_once(SEPARATOR).unwrap_or((&text, ""));
        if code == OWN_CODE {
            pieces.add(self.own_message(content).map(StreamPiece::Message));
            return;
        }
        pieces.add_screen(bytes);
        pieces.add(standard_message(code, content).map(StreamPiece::Standard));
    }

    fn own_message(&self, content: &str) -> Option<Message> {
        let (secret, message) = content.split_once(SEPARATOR)?;
        if secret != self.secret {
            return None;
        }
        let (kind, body) = message.split_once(SEPARATOR).unwrap_or((message, ""));
        Some(Message {
            kind: kind.into(),
            body: body.into(),
        })
    }
}

#[derive(Default)]
struct Pieces {
    pieces: Vec<StreamPiece>,
    screen: Vec<u8>,
}

impl Pieces {
    fn add_screen(&mut self, bytes: &[u8]) {
        self.screen.extend_from_slice(bytes);
    }

    fn add(&mut self, piece: Option<StreamPiece>) {
        let Some(piece) = piece else { return };
        self.close_screen();
        self.pieces.push(piece);
    }

    fn close_screen(&mut self) {
        if self.screen.is_empty() {
            return;
        }
        let screen = std::mem::take(&mut self.screen);
        self.pieces.push(StreamPiece::Screen(screen));
    }

    fn finish(mut self) -> Vec<StreamPiece> {
        self.close_screen();
        self.pieces
    }
}

fn sequence_start(bytes: &[u8]) -> usize {
    let mut searched = 0;
    while let Some(offset) = bytes[searched..].iter().position(|byte| *byte == ESCAPE) {
        let start = searched + offset;
        let rest = &bytes[start..];
        if rest.starts_with(START) || START.starts_with(rest) {
            return start;
        }
        searched = start + 1;
    }
    bytes.len()
}

fn complete_sequence(bytes: &[u8]) -> Option<Sequence> {
    let ends_message = |byte: &u8| matches!(*byte, BELL | ESCAPE | CANCEL | SUBSTITUTE);
    let body_end = START.len() + bytes[START.len()..].iter().position(ends_message)?;
    let rest = &bytes[body_end..];
    let is_cut_off = rest.len() < STRING_TERMINATOR.len() && rest[0] == ESCAPE;
    if is_cut_off {
        return None;
    }
    Some(Sequence {
        body: START.len()..body_end,
        end: body_end + terminator_length(rest),
    })
}

fn terminator_length(rest: &[u8]) -> usize {
    if rest.starts_with(STRING_TERMINATOR) {
        return STRING_TERMINATOR.len();
    }
    usize::from(rest[0] != ESCAPE)
}

fn standard_message(code: &str, content: &str) -> Option<StandardMessage> {
    match code {
        FOLDER_CODE => folder_from_address(content).map(StandardMessage::Folder),
        PROMPT_MARK_CODE => prompt_mark(content),
        PROGRESS_CODE => progress_report(content).map(StandardMessage::Progress),
        _ => None,
    }
}

fn prompt_mark(content: &str) -> Option<StandardMessage> {
    let mut values = content.split(SEPARATOR);
    match values.next()? {
        COMMAND_STARTED_MARK => Some(StandardMessage::CommandStarted),
        COMMAND_FINISHED_MARK => {
            let status = values.next().and_then(|value| value.parse().ok());
            Some(StandardMessage::CommandFinished(status.map(ExitStatus)))
        }
        _ => None,
    }
}

fn progress_report(content: &str) -> Option<ProgressReport> {
    let mut values = content.split(SEPARATOR);
    if values.next() != Some(PROGRESS_KIND) {
        return None;
    }
    let kind = values.next().and_then(progress_kind);
    let percentage = values
        .next()
        .and_then(|value| value.parse().ok())
        .map(Percentage::limited);
    Some(ProgressReport {
        code: content.into(),
        progress: kind.map(|kind| Progress { kind, percentage }),
    })
}

fn progress_kind(code: &str) -> Option<ProgressKind> {
    match code {
        "1" => Some(ProgressKind::Normal),
        "2" => Some(ProgressKind::Failed),
        "3" => Some(ProgressKind::Unmeasured),
        "4" => Some(ProgressKind::Paused),
        _ => None,
    }
}

fn folder_from_address(address: &str) -> Option<PathBuf> {
    let is_file_address = Url::parse(address).is_ok_and(|url| url.scheme() == "file");
    if !is_file_address {
        return None;
    }
    let after_scheme = address.split_once("//")?.1;
    let path = &after_scheme[after_scheme.find('/')?..];
    let folder = decode_percent(path.as_bytes());
    Some(system_path(&folder))
}

#[cfg(unix)]
fn system_path(folder: &str) -> PathBuf {
    PathBuf::from(folder)
}

#[cfg(windows)]
fn system_path(folder: &str) -> PathBuf {
    crate::shells::posix_paths::windows_path(folder)
}

fn decode_percent(text: &[u8]) -> String {
    let mut decoded = Vec::with_capacity(text.len());
    let mut position = 0;
    while position < text.len() {
        let escaped = escaped_byte(&text[position..]);
        decoded.push(escaped.unwrap_or(text[position]));
        position += escaped.map_or(1, |_| ESCAPED_BYTE_LENGTH);
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

fn escaped_byte(text: &[u8]) -> Option<u8> {
    let digits = text.strip_prefix(b"%")?.get(..ESCAPED_BYTE_LENGTH - 1)?;
    let digits = std::str::from_utf8(digits).ok()?;
    u8::from_str_radix(digits, HEX_BASE).ok()
}
