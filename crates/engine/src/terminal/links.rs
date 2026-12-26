use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use regex::Regex;
use url::Url;

use super::emulator::{Emulator, is_text_cell};
use crate::contract::shells::Platform;
use crate::contract::snapshot::{FilePosition, LinkTarget};
use crate::network_paths::UntrustedPath;

const OPENABLE_SCHEMES: [&str; 4] = ["http", "https", "mailto", "ftp"];
const FILE_SCHEME: &str = "file";
const HOME_PREFIX: &str = "~/";
const LONGEST_LINK_ROWS: i32 = 50;
const UNLIKELY_LAST_CHARACTERS: [char; 8] = ['.', ',', ';', ':', '!', '?', '\'', '"'];

static ADDRESS: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r#"(?:https?|ftp|file)://[^\s<>"'`{}|\\^]+|mailto:[^\s<>"'`]+"#).ok()
});
static PATH: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r#"(?:[A-Za-z]:)?[^\s<>"'`|:()\[\]{},;*?]+(?::\d+(?::\d+)?|\(\d+(?:,\d+)?\))?"#).ok()
});
static POSITION: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"[:(](?<line>\d+)(?:[:,](?<column>\d+))?\)?$").ok());

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FoundLink {
    pub cells: RangeInclusive<Point>,
    pub target: LinkTarget,
}

#[derive(Clone, Debug)]
pub struct LinkFolders {
    pub current: Option<PathBuf>,
    pub home: PathBuf,
}

impl LinkFolders {
    fn has_found(&self, path: &Path) -> bool {
        let untrusted_path = UntrustedPath {
            path,
            current_folder: self.current.as_deref(),
        };
        untrusted_path.may_be_looked_up(Platform::current()) && path.exists()
    }
}

#[derive(Clone, Debug)]
pub enum OutputOrigin {
    ThisComputer(LinkFolders),
    Elsewhere,
}

impl OutputOrigin {
    const fn folders(&self) -> Option<&LinkFolders> {
        match self {
            Self::ThisComputer(folders) => Some(folders),
            Self::Elsewhere => None,
        }
    }
}

pub fn find(output: &Emulator, point: Point, origin: &OutputOrigin) -> Option<FoundLink> {
    if let Some(link) = link_set_by_program(output, point, origin) {
        return Some(link);
    }
    let line = LogicalLine::around(output, point);
    let position = line.position_of(point)?;
    line.address_at(position, origin)
        .or_else(|| line.file_at(position, origin.folders()?))
}

fn link_set_by_program(
    output: &Emulator,
    point: Point,
    origin: &OutputOrigin,
) -> Option<FoundLink> {
    let grid = output.term().grid();
    let link = grid[point].hyperlink()?;
    let row = &grid[point.line];
    let belongs_to_link = |column: &usize| row[Column(*column)].hyperlink().as_ref() == Some(&link);
    let first = (0..=point.column.0)
        .rev()
        .take_while(belongs_to_link)
        .last()?;
    let last = (point.column.0..row.len())
        .take_while(belongs_to_link)
        .last()?;
    Some(FoundLink {
        cells: Point::new(point.line, Column(first))..=Point::new(point.line, Column(last)),
        target: openable_address(link.uri(), origin)?,
    })
}

fn openable_address(address: &str, origin: &OutputOrigin) -> Option<LinkTarget> {
    let url = Url::parse(address).ok()?;
    if url.scheme() == FILE_SCHEME {
        return file_of(&url, origin.folders()?);
    }
    OPENABLE_SCHEMES
        .contains(&url.scheme())
        .then(|| LinkTarget::Address(address.into()))
}

fn file_of(address: &Url, folders: &LinkFolders) -> Option<LinkTarget> {
    let mut address = address.clone();
    let _ = address.set_host(None);
    let path = address.to_file_path().ok()?;
    folders.has_found(&path).then_some(LinkTarget::File {
        path,
        position: None,
    })
}

struct LogicalLine {
    text: String,
    characters: Vec<PlacedCharacter>,
}

struct PlacedCharacter {
    text_position: usize,
    point: Point,
}

impl LogicalLine {
    fn around(output: &Emulator, point: Point) -> Self {
        let mut line = Self {
            text: String::new(),
            characters: Vec::new(),
        };
        for row in rows_of_line(output, point.line) {
            line.add_row(output, row);
        }
        line
    }

    fn add_row(&mut self, output: &Emulator, line: Line) {
        let row = &output.term().grid()[line];
        let columns = (0..row.len()).map(Column);
        for column in columns.filter(|column| is_text_cell(&row[*column])) {
            self.characters.push(PlacedCharacter {
                text_position: self.text.len(),
                point: Point::new(line, column),
            });
            self.text.push(row[column].c);
        }
    }

    fn position_of(&self, point: Point) -> Option<usize> {
        self.characters
            .iter()
            .rev()
            .find(|character| character.point <= point)
            .map(|character| character.text_position)
    }

    fn address_at(&self, position: usize, origin: &OutputOrigin) -> Option<FoundLink> {
        let found = match_at(ADDRESS.as_ref()?, &self.text, position)?;
        let address = without_punctuation(found.as_str());
        self.link(
            found.start()..=found.start() + address.len(),
            openable_address(address, origin)?,
        )
    }

    fn file_at(&self, position: usize, folders: &LinkFolders) -> Option<FoundLink> {
        let found = match_at(PATH.as_ref()?, &self.text, position)?;
        let text = without_punctuation(found.as_str());
        self.link(
            found.start()..=found.start() + text.len(),
            existing_file(text, folders)?,
        )
    }

    fn link(&self, text: RangeInclusive<usize>, target: LinkTarget) -> Option<FoundLink> {
        let mut cells = self
            .characters
            .iter()
            .filter(|character| {
                character.text_position >= *text.start() && character.text_position < *text.end()
            })
            .map(|character| character.point);
        let first = cells.next()?;
        let last = cells.next_back().unwrap_or(first);
        Some(FoundLink {
            cells: first..=last,
            target,
        })
    }
}

fn rows_of_line(output: &Emulator, line: Line) -> impl Iterator<Item = Line> {
    let term = output.term();
    let highest = (line - LONGEST_LINK_ROWS).max(term.topmost_line());
    let lowest = (line + LONGEST_LINK_ROWS).min(term.bottommost_line());
    let mut first = line;
    while first > highest && output.is_continued(first - 1) {
        first -= 1;
    }
    let mut last = line;
    while last < lowest && output.is_continued(last) {
        last += 1;
    }
    (first.0..=last.0).map(Line)
}

fn match_at<'text>(
    pattern: &Regex,
    text: &'text str,
    position: usize,
) -> Option<regex::Match<'text>> {
    pattern
        .find_iter(text)
        .find(|found| found.range().contains(&position))
}

fn without_punctuation(text: &str) -> &str {
    let trimmed = text.trim_end_matches(UNLIKELY_LAST_CHARACTERS);
    let has_opening = trimmed.contains('(');
    if has_opening {
        return trimmed;
    }
    trimmed.trim_end_matches(')')
}

fn existing_file(text: &str, folders: &LinkFolders) -> Option<LinkTarget> {
    let whole_path = full_path(text, folders)?;
    if folders.has_found(&whole_path) {
        return Some(LinkTarget::File {
            path: whole_path,
            position: None,
        });
    }
    let position = POSITION.as_ref()?.captures(text)?;
    let path = full_path(&text[..position.get(0)?.start()], folders)?;
    folders.has_found(&path).then_some(LinkTarget::File {
        path,
        position: file_position(&position),
    })
}

fn file_position(captures: &regex::Captures<'_>) -> Option<FilePosition> {
    let number = |name| captures.name(name)?.as_str().parse().ok();
    Some(FilePosition {
        line: number("line")?,
        column: number("column"),
    })
}

fn full_path(text: &str, folders: &LinkFolders) -> Option<PathBuf> {
    if let Some(inside_home) = text.strip_prefix(HOME_PREFIX) {
        return Some(folders.home.join(inside_home));
    }
    let path = Path::new(text);
    if path.is_absolute() {
        return Some(path.into());
    }
    Some(folders.current.as_ref()?.join(path))
}
