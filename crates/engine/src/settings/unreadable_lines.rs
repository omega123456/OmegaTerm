use std::collections::BTreeMap;

use toml_edit::{Document, TomlError};

use super::text_format::TextFormat;

const STAND_IN: &str = "omegaterm-unreadable-line-";
const REPEATED_NAME_ERROR: &str = "duplicate key";
const SECTION_START: char = '[';
const VALUE_SEPARATOR: char = '=';
const COMMENT_START: char = '#';
const LINE_END: char = '\n';

#[derive(Clone, Debug)]
pub struct ReadableText {
    document: Document<String>,
    lines: StandInLines,
    format: TextFormat,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnreadableLine {
    pub line: usize,
    pub text: String,
    pub is_repeated: bool,
}

#[derive(Clone, Debug)]
struct StandInLines {
    lines: Vec<String>,
    originals: BTreeMap<usize, String>,
    unreadable: Vec<UnreadableLine>,
}

pub fn is_stand_in(text: &str) -> bool {
    text.starts_with(STAND_IN)
}

impl ReadableText {
    pub fn of(text: &str) -> Option<Self> {
        let mut lines = StandInLines::new(&TextFormat::remove_from(text));
        let document = loop {
            match Document::parse(lines.joined()) {
                Ok(document) => break document,
                Err(error) => lines.set_aside_cause_of(&error)?,
            }
        };
        Some(Self {
            document,
            lines,
            format: TextFormat::of(text),
        })
    }

    pub const fn document(&self) -> &Document<String> {
        &self.document
    }

    pub fn unreadable_lines(&self) -> &[UnreadableLine] {
        &self.lines.unreadable
    }

    pub fn with_original_lines(&self, edited_text: &str) -> String {
        self.format.apply_to(&self.lines.restored_in(edited_text))
    }
}

impl StandInLines {
    fn new(text: &str) -> Self {
        Self {
            lines: text.split(LINE_END).map(String::from).collect(),
            originals: BTreeMap::new(),
            unreadable: Vec::new(),
        }
    }

    fn joined(&self) -> String {
        self.lines.join("\n")
    }

    fn set_aside_cause_of(&mut self, error: &TomlError) -> Option<()> {
        let position = self.position_of_cause(error);
        let line = self.lines.get(position)?.clone();
        if is_comment_or_blank(&line) {
            return None;
        }
        let is_first_attempt = !self.originals.contains_key(&position);
        let original = self.originals.entry(position).or_insert(line).clone();
        let stand_in = LineStandIn::new(position, &original);
        if is_first_attempt && let Some(entry) = stand_in.as_entry() {
            self.lines[position] = entry;
            return Some(());
        }
        self.unreadable.push(UnreadableLine {
            line: position + 1,
            text: original.trim().into(),
            is_repeated: self.is_repeated_at(position),
        });
        self.lines[position] = stand_in.as_section_or_comment();
        Some(())
    }

    fn is_repeated_at(&self, position: usize) -> bool {
        Document::parse(self.lines[..=position].join("\n"))
            .is_err_and(|error| error.message().contains(REPEATED_NAME_ERROR))
    }

    fn position_of_cause(&self, error: &TomlError) -> usize {
        let last_position = self.lines.len() - 1;
        let error_position = error.span().map_or(last_position, |span| {
            self.joined()[..span.start].matches(LINE_END).count()
        });
        (0..=error_position)
            .rev()
            .find(|count| self.can_read_first(*count))
            .unwrap_or_default()
    }

    fn can_read_first(&self, line_count: usize) -> bool {
        Document::parse(self.lines[..line_count].join("\n")).is_ok()
    }

    fn restored_in(&self, edited_text: &str) -> String {
        edited_text
            .split(LINE_END)
            .map(|line| self.original_of(line).unwrap_or(line))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn original_of(&self, line: &str) -> Option<&str> {
        let (_, after_stand_in) = line.split_once(STAND_IN)?;
        let position_text: String = after_stand_in
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        let position = position_text.parse().ok()?;
        self.originals.get(&position).map(String::as_str)
    }
}

struct LineStandIn<'line> {
    name: String,
    original: &'line str,
}

impl<'line> LineStandIn<'line> {
    fn new(position: usize, original: &'line str) -> Self {
        Self {
            name: format!("{STAND_IN}{position}"),
            original,
        }
    }

    fn as_entry(&self) -> Option<String> {
        let (setting, value) = self.original.split_once(VALUE_SEPARATOR)?;
        let looks_like_setting =
            !setting.trim().is_empty() && !setting.contains([SECTION_START, COMMENT_START]);
        let comment = value
            .rfind(COMMENT_START)
            .map_or("", |start| &value[start..]);
        looks_like_setting.then(|| format!("{setting}= \"{}\" {comment}", self.name))
    }

    fn as_section_or_comment(&self) -> String {
        if self.original.trim_start().starts_with(SECTION_START) {
            return format!("[{}]", self.name);
        }
        format!("# {}", self.name)
    }
}

fn is_comment_or_blank(line: &str) -> bool {
    let line = line.trim();
    line.is_empty() || line.starts_with(COMMENT_START)
}
