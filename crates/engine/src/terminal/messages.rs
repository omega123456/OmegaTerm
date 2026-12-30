use std::ops::RangeInclusive;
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
const LINK_START: &[u8] = b"\x1b]8;";
const END_OF_LINK: &[u8] = b"\x1b]8;;\x1b\\";
const FIRST_BYTES_AFTER_ESCAPE: RangeInclusive<u8> = b' '..=b'~';
const LONGEST_MESSAGE: usize = 4_000_000;
const LONGEST_SEQUENCE_ON_SCREEN: usize = 8_192;
const SEPARATOR: char = ';';
const HEX_BASE: u32 = 16;
const ESCAPED_BYTE_LENGTH: usize = 3;

const OWN_START: &str = "9278;";
const MANUAL_PROMPT: &[u8] = b"$ ";
const FOLDER_CODE: &str = "7";
const PROGRESS_CODE: &str = "9";
const PROMPT_MARK_CODE: &str = "133";
const PROGRESS_KIND: &str = "4";
const COMMAND_TEXT_PREFIX: &str = "cmdline_url=";
const PROMPT_STARTED_MARK: &str = "A";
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
    PromptStarted,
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

struct PromptReceipt {
    sequence: String,
    confirmed: Message,
}

pub struct Scanner {
    prompt_receipt: Option<PromptReceipt>,
    hides_manual_prompt: bool,
    accepted_secrets: Vec<String>,
    pending: PendingBytes,
}

struct PendingBytes {
    bytes: Vec<u8>,
    used: usize,
    searched: usize,
    is_cut: bool,
}

impl Default for PendingBytes {
    fn default() -> Self {
        Self {
            bytes: Vec::new(),
            used: 0,
            searched: START.len(),
            is_cut: false,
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
        self.is_cut = false;
    }

    fn mark_searched(&mut self) {
        self.searched = self.unused().len().saturating_sub(1).max(START.len());
    }

    const fn is_too_long(&self, sequence_length: usize) -> bool {
        self.is_cut || sequence_length > LONGEST_MESSAGE
    }

    fn cut(&mut self) {
        let mut start_and_last_escape = self.recognisable_start().to_vec();
        if self.unused().ends_with(&[ESCAPE]) {
            start_and_last_escape.push(ESCAPE);
        }
        *self = Self {
            bytes: start_and_last_escape,
            is_cut: true,
            ..Self::default()
        };
    }

    fn recognisable_start(&self) -> &'static [u8] {
        if self.unused().starts_with(LINK_START) {
            return LINK_START;
        }
        START
    }

    fn wait_for_end_of_sequence(&mut self) {
        self.mark_searched();
        if self.is_too_long(self.unused().len()) {
            self.cut();
        }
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

impl Sequence {
    const fn is_interrupted(&self) -> bool {
        self.end == self.body_end
    }
}

impl Scanner {
    pub fn new(secret: String) -> Self {
        Self {
            prompt_receipt: None,
            hides_manual_prompt: false,
            accepted_secrets: vec![secret],
            pending: PendingBytes::default(),
        }
    }

    pub fn accept(&mut self, secret: String) {
        self.accepted_secrets.push(secret);
    }

    pub fn expect_prompt(&mut self, token: &str, confirmed: Message) {
        let marker = match confirmed.kind.as_str() {
            "plain" => "aborted",
            _ => "receipt",
        };
        let sequence = format!("{OWN_START}{token};{marker}");
        self.prompt_receipt = Some(PromptReceipt {
            sequence,
            confirmed,
        });
    }

    pub fn stop_accepting(&mut self, secret: &str) {
        let belongs_to_shell = self
            .prompt_receipt
            .as_ref()
            .is_some_and(|receipt| receipt.confirmed.secret == secret);
        if belongs_to_shell {
            self.prompt_receipt = None;
        }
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
        if self.hides_manual_prompt && !self.skip_manual_prompt() {
            return false;
        }
        self.take_text(pieces);
        if starts_with_useless_escape(self.pending.unused()) {
            self.pending.mark_used(1);
            return true;
        }
        if !self.pending.unused().starts_with(START) {
            return false;
        }
        let Some(sequence) = complete_sequence(&self.pending) else {
            self.pending.wait_for_end_of_sequence();
            return false;
        };
        self.read_sequence(&sequence, pieces);
        self.pending.mark_used(sequence.end);
        true
    }

    fn skip_manual_prompt(&mut self) -> bool {
        let bytes = self.pending.unused();
        let incomplete = bytes.len() < MANUAL_PROMPT.len() && MANUAL_PROMPT.starts_with(bytes);
        if incomplete {
            return false;
        }
        self.hides_manual_prompt = false;
        if bytes.starts_with(MANUAL_PROMPT) {
            self.pending.mark_used(MANUAL_PROMPT.len());
        }
        true
    }

    fn take_text(&mut self, pieces: &mut Pieces) {
        let end = text_length(self.pending.unused());
        if end > 0 {
            pieces.add_screen(&self.pending.unused()[..end]);
            self.pending.mark_used(end);
        }
    }

    fn read_sequence(&mut self, sequence: &Sequence, pieces: &mut Pieces) {
        let bytes = &self.pending.unused()[..sequence.end];
        if self.pending.is_too_long(bytes.len()) {
            pieces.drop_sequence(bytes);
            return;
        }
        let body = String::from_utf8_lossy(&bytes[START.len()..sequence.body_end]);
        let is_receipt = self
            .prompt_receipt
            .as_ref()
            .is_some_and(|receipt| receipt.sequence == body && bytes.last() == Some(&BELL));
        if is_receipt {
            let confirmed = self.prompt_receipt.take().map(|receipt| receipt.confirmed);
            self.hides_manual_prompt = confirmed
                .as_ref()
                .is_some_and(|message| message.kind == "confirmed");
            pieces.add(confirmed.map(StreamPiece::Message));
            return;
        }
        match self.recognise(&body) {
            Recognised::Own(message) => pieces.add(message.map(StreamPiece::Message)),
            Recognised::Standard(message) => {
                pieces.add_sequence_for_screen(bytes, sequence.is_interrupted());
                pieces.add(message.map(StreamPiece::Standard));
            }
        }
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
        if kind == "confirmed" {
            return None;
        }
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

    fn add_sequence_for_screen(&mut self, sequence: &[u8], is_interrupted: bool) {
        if sequence.len() > LONGEST_SEQUENCE_ON_SCREEN {
            self.drop_sequence(sequence);
            return;
        }
        self.add_screen(sequence);
        if is_interrupted {
            self.add_screen(STRING_TERMINATOR);
        }
    }

    fn drop_sequence(&mut self, sequence: &[u8]) {
        if sequence.starts_with(LINK_START) {
            self.add_screen(END_OF_LINK);
        }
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

fn text_length(bytes: &[u8]) -> usize {
    let mut searched = 0;
    while let Some(offset) = bytes[searched..].iter().position(|byte| *byte == ESCAPE) {
        let start = searched + offset;
        if !belongs_to_text(&bytes[start..]) {
            return start;
        }
        searched = start + 1;
    }
    bytes.len()
}

fn belongs_to_text(escape_and_rest: &[u8]) -> bool {
    let is_last_byte = escape_and_rest.len() == 1;
    let is_message = escape_and_rest.starts_with(START);
    !is_last_byte && !is_message && !starts_with_useless_escape(escape_and_rest)
}

fn starts_with_useless_escape(bytes: &[u8]) -> bool {
    match bytes {
        [ESCAPE, next, ..] => !FIRST_BYTES_AFTER_ESCAPE.contains(next),
        _ => false,
    }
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
        PROMPT_STARTED_MARK => Some(StandardMessage::PromptStarted),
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
