use std::path::PathBuf;

use url::Url;

use crate::contract::activity::ExitStatus;
use crate::contract::agents::{Percentage, Progress, ProgressKind};
use crate::shells::posix_paths::path_from_fish;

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

const OWN_START: &str = "9278;";
const FOLDER_CODE: &str = "7";
const PROGRESS_CODE: &str = "9";
const PROMPT_MARK_CODE: &str = "133";
const PROGRESS_KIND: &str = "4";
const COMMAND_TEXT_PREFIX: &str = "cmdline_url=";
const COMMAND_STARTED_MARK: &str = "C";
const COMMAND_FINISHED_MARK: &str = "D";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Message {
    pub secret: String,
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
    CommandStarted(Option<String>),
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
    accepted_secrets: Vec<String>,
    pending: PendingBytes,
}

struct PendingBytes {
    bytes: Vec<u8>,
    used: usize,
    searched: usize,
}

impl Default for PendingBytes {
    fn default() -> Self {
        Self {
            bytes: Vec::new(),
            used: 0,
            searched: START.len(),
        }
    }
}

impl PendingBytes {
    fn add(&mut self, bytes: &[u8]) {
        self.bytes.drain(..self.used);
        self.used = 0;
        self.bytes.extend_from_slice(bytes);
    }

    fn unused(&self) -> &[u8] {
        &self.bytes[self.used..]
    }

    const fn mark_used(&mut self, count: usize) {
        self.used += count;
        self.searched = START.len();
    }

    fn mark_searched(&mut self) {
        self.searched = self.unused().len().saturating_sub(1).max(START.len());
    }
}

enum Recognised {
    Own(Option<Message>),
    Standard(Option<StandardMessage>),
}

struct Sequence {
    body_end: usize,
    end: usize,
}

impl Scanner {
    pub fn new(secret: String) -> Self {
        Self {
            accepted_secrets: vec![secret],
            pending: PendingBytes::default(),
        }
    }

    pub fn accept(&mut self, secret: String) {
        self.accepted_secrets.push(secret);
    }

    pub fn stop_accepting(&mut self, secret: &str) {
        self.accepted_secrets.retain(|accepted| accepted != secret);
    }

    pub fn add(&mut self, bytes: &[u8]) {
        self.pending.add(bytes);
    }

    pub fn pieces_up_to_a_message(&mut self) -> Vec<StreamPiece> {
        let mut pieces = Pieces::default();
        while !pieces.end_with_a_message() && self.take_next(&mut pieces) {}
        pieces.finish()
    }

    pub fn split(&mut self, bytes: &[u8]) -> Vec<StreamPiece> {
        self.add(bytes);
        let mut pieces = Pieces::default();
        while self.take_next(&mut pieces) {}
        pieces.finish()
    }

    fn take_next(&mut self, pieces: &mut Pieces) -> bool {
        self.take_text_before_sequence(pieces);
        if !self.pending.unused().starts_with(START) {
            return false;
        }
        let Some(sequence) = complete_sequence(&self.pending) else {
            self.pending.mark_searched();
            return self.give_up_on_endless_message(pieces);
        };
        let bytes = &self.pending.unused()[..sequence.end];
        let body = String::from_utf8_lossy(&bytes[START.len()..sequence.body_end]);
        match self.recognise(&body) {
            Recognised::Own(message) => pieces.add(message.map(StreamPiece::Message)),
            Recognised::Standard(message) => {
                pieces.add_screen(bytes);
                pieces.add(message.map(StreamPiece::Standard));
            }
        }
        self.pending.mark_used(sequence.end);
        true
    }

    fn take_text_before_sequence(&mut self, pieces: &mut Pieces) {
        let start = sequence_start(self.pending.unused());
        if start > 0 {
            pieces.add_screen(&self.pending.unused()[..start]);
            self.pending.mark_used(start);
        }
    }

    fn give_up_on_endless_message(&mut self, pieces: &mut Pieces) -> bool {
        if self.pending.unused().len() > LONGEST_MESSAGE {
            pieces.add_screen(self.pending.unused());
            self.pending = PendingBytes::default();
        }
        false
    }

    fn recognise(&self, body: &str) -> Recognised {
        body.strip_prefix(OWN_START).map_or_else(
            || Recognised::Standard(standard_message(body)),
            |content| Recognised::Own(self.own_message(content)),
        )
    }

    fn own_message(&self, content: &str) -> Option<Message> {
        let (secret, message) = content.split_once(SEPARATOR)?;
        let is_accepted = self.accepted_secrets.iter().any(|known| known == secret);
        if !is_accepted {
            return None;
        }
        let (kind, body) = message.split_once(SEPARATOR).unwrap_or((message, ""));
        Some(Message {
            secret: secret.into(),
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
    fn end_with_a_message(&self) -> bool {
        matches!(self.pieces.last(), Some(StreamPiece::Message(_)))
    }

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

fn complete_sequence(pending: &PendingBytes) -> Option<Sequence> {
    let bytes = pending.unused();
    let ends_message = |byte: &u8| matches!(*byte, BELL | ESCAPE | CANCEL | SUBSTITUTE);
    let body_end = pending.searched + bytes[pending.searched..].iter().position(ends_message)?;
    let rest = &bytes[body_end..];
    let is_cut_off = rest.len() < STRING_TERMINATOR.len() && rest[0] == ESCAPE;
    if is_cut_off {
        return None;
    }
    Some(Sequence {
        body_end,
        end: body_end + terminator_length(rest),
    })
}

fn terminator_length(rest: &[u8]) -> usize {
    if rest.starts_with(STRING_TERMINATOR) {
        return STRING_TERMINATOR.len();
    }
    usize::from(rest[0] != ESCAPE)
}

fn standard_message(body: &str) -> Option<StandardMessage> {
    let (code, content) = body.split_once(SEPARATOR)?;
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
        COMMAND_STARTED_MARK => Some(StandardMessage::CommandStarted(command_text(values))),
        COMMAND_FINISHED_MARK => {
            let status = values.next().and_then(|value| value.parse().ok());
            Some(StandardMessage::CommandFinished(status.map(ExitStatus)))
        }
        _ => None,
    }
}

fn command_text<'values>(mut details: impl Iterator<Item = &'values str>) -> Option<String> {
    details
        .find_map(|detail| detail.strip_prefix(COMMAND_TEXT_PREFIX))
        .map(|text| decode_percent(text.as_bytes()))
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
    Some(path_from_fish(&folder))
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
