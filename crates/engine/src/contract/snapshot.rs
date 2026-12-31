use std::path::PathBuf;
use std::sync::Arc;

use super::colour_roles::ColourRole;
use super::colours::Colour;
use super::settings::CursorShape;

const SMALLEST_COLUMNS: u16 = 20;
const SMALLEST_ROWS: u16 = 5;
const USUAL_COLUMNS: u16 = 80;
const USUAL_ROWS: u16 = 24;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PaneSize {
    pub columns: u16,
    pub rows: u16,
}

impl PaneSize {
    pub const SMALLEST: Self = Self {
        columns: SMALLEST_COLUMNS,
        rows: SMALLEST_ROWS,
    };
}

impl Default for PaneSize {
    fn default() -> Self {
        Self {
            columns: USUAL_COLUMNS,
            rows: USUAL_ROWS,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum CellColour {
    Role(ColourRole),
    Indexed(u8),
    Exact(Colour),
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum UnderlineShape {
    Single,
    Double,
    Curly,
    Dotted,
    Dashed,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Underline {
    pub shape: UnderlineShape,
    pub colour: Option<CellColour>,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct CellStyle {
    pub foreground: CellColour,
    pub background: CellColour,
    pub is_bold: bool,
    pub is_faint: bool,
    pub is_italic: bool,
    pub is_struck_through: bool,
    pub underline: Option<Underline>,
}

impl Default for CellStyle {
    fn default() -> Self {
        Self {
            foreground: CellColour::Role(ColourRole::Foreground),
            background: CellColour::Role(ColourRole::Background),
            is_bold: false,
            is_faint: false,
            is_italic: false,
            is_struck_through: false,
            underline: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum CellWidth {
    #[default]
    Single,
    Double,
    CoveredByPrevious,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct Cell {
    pub character: char,
    pub combining_characters: Option<Arc<str>>,
    pub width: CellWidth,
    pub style: CellStyle,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            character: ' ',
            combining_characters: None,
            width: CellWidth::default(),
            style: CellStyle::default(),
        }
    }
}

#[derive(Clone, Debug, Default, Eq, Hash, PartialEq)]
pub struct SnapshotRow {
    pub cells: Vec<Cell>,
    pub continues_on_next_row: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TextArea {
    Output,
    CommandLine,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GridPoint {
    pub area: TextArea,
    pub visible_row: usize,
    pub column: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CellRange {
    pub first: GridPoint,
    pub last: GridPoint,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Cursor {
    pub visible_row: usize,
    pub column: usize,
    pub requested_shape: Option<CursorShape>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ScrollPosition {
    pub total_lines: usize,
    pub lines_below: usize,
}

impl ScrollPosition {
    pub fn lines_out_of_sight(self, visible_rows: u16) -> usize {
        self.total_lines.saturating_sub(usize::from(visible_rows))
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum MouseReporting {
    #[default]
    Off,
    Clicks,
    ClicksAndDrags,
    Everything,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ProgramModes {
    pub has_bracketed_paste: bool,
    pub has_alternate_screen: bool,
    pub mouse: MouseReporting,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SearchResults {
    pub visible_matches: Vec<CellRange>,
    pub current_match: Option<CellRange>,
    pub current_number: usize,
    pub total: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Completion {
    pub text: String,
    pub description: Option<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CompletionList {
    pub entries: Vec<Completion>,
    pub selected: Option<usize>,
    pub shared_prefix: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CommandLineSnapshot {
    pub rows: Vec<Arc<SnapshotRow>>,
    pub cursor: Option<Cursor>,
    pub completions: Option<CompletionList>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PaneSnapshot {
    pub size: PaneSize,
    pub output_rows: Vec<Arc<SnapshotRow>>,
    pub output_cursor: Option<Cursor>,
    pub command_line: Option<CommandLineSnapshot>,
    pub scroll: ScrollPosition,
    pub modes: ProgramModes,
    pub selection: Option<CellRange>,
    pub search: Option<SearchResults>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilePosition {
    pub line: usize,
    pub column: Option<usize>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LinkTarget {
    Address(String),
    File {
        path: PathBuf,
        position: Option<FilePosition>,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Link {
    pub range: CellRange,
    pub target: LinkTarget,
}
