use std::cell::OnceCell;
use std::sync::Arc;

use alacritty_terminal::grid::Row;
use alacritty_terminal::index::Column;
use alacritty_terminal::term::cell::{Cell as TerminalCell, Flags};
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};

use super::colour_marks::{ansi_role, role_marked_by};
use crate::contract::colour_roles::ColourRole;
use crate::contract::colours::Colour;
use crate::contract::snapshot::{
    Cell, CellColour, CellStyle, CellWidth, SnapshotRow, Underline, UnderlineShape,
};

const FINGERPRINT_FACTOR: u64 = 31;

#[derive(Default)]
pub struct SharedRows {
    last_rows: Vec<Arc<SnapshotRow>>,
}

impl SharedRows {
    pub fn share(&mut self, rows: impl Iterator<Item = SnapshotRow>) -> Vec<Arc<SnapshotRow>> {
        let mut last_rows = LastRows::new(&self.last_rows);
        let shared: Vec<_> = rows.map(|row| last_rows.share(row)).collect();
        self.last_rows.clone_from(&shared);
        shared
    }
}

struct LastRows<'rows> {
    rows: &'rows [Arc<SnapshotRow>],
    text_fingerprints: OnceCell<Vec<u64>>,
    same_place: usize,
    place_after_last_found: usize,
}

impl<'rows> LastRows<'rows> {
    const fn new(rows: &'rows [Arc<SnapshotRow>]) -> Self {
        Self {
            rows,
            text_fingerprints: OnceCell::new(),
            same_place: 0,
            place_after_last_found: 0,
        }
    }

    fn share(&mut self, row: SnapshotRow) -> Arc<SnapshotRow> {
        let found = self.place_of(&row);
        self.same_place += 1;
        self.place_after_last_found = found.unwrap_or(self.place_after_last_found) + 1;
        found.map_or_else(|| Arc::new(row), |place| Arc::clone(&self.rows[place]))
    }

    fn place_of(&self, row: &SnapshotRow) -> Option<usize> {
        if self.has(row, self.place_after_last_found) {
            return Some(self.place_after_last_found);
        }
        let is_shifted = self.place_after_last_found != self.same_place;
        if is_shifted && self.has(row, self.same_place) {
            return Some(self.same_place);
        }
        self.look_everywhere(row)
    }

    fn has(&self, row: &SnapshotRow, place: usize) -> bool {
        self.rows.get(place).is_some_and(|last| **last == *row)
    }

    fn look_everywhere(&self, row: &SnapshotRow) -> Option<usize> {
        let wanted = text_fingerprint(row);
        let fingerprints = self.text_fingerprints();
        (0..self.rows.len())
            .filter(|place| fingerprints[*place] == wanted)
            .find(|place| self.has(row, *place))
    }

    fn text_fingerprints(&self) -> &[u64] {
        self.text_fingerprints
            .get_or_init(|| self.rows.iter().map(|row| text_fingerprint(row)).collect())
    }
}

fn text_fingerprint(row: &SnapshotRow) -> u64 {
    row.cells.iter().fold(0, |fingerprint, cell| {
        fingerprint
            .wrapping_mul(FINGERPRINT_FACTOR)
            .wrapping_add(cell.character.into())
    })
}

pub fn snapshot_row(row: &Row<TerminalCell>, changed_colours: &Colors) -> SnapshotRow {
    let columns = (0..row.len()).map(Column);
    let continues_on_next_row = row
        .last()
        .is_some_and(|cell| cell.flags.contains(Flags::WRAPLINE));
    SnapshotRow {
        cells: columns
            .map(|column| snapshot_cell(&row[column], changed_colours))
            .collect(),
        continues_on_next_row,
    }
}

pub fn is_blank(row: &Row<TerminalCell>) -> bool {
    row[..].iter().all(is_blank_cell)
}

fn is_blank_cell(cell: &TerminalCell) -> bool {
    let is_empty = cell.c == ' ' || cell.c == '\t';
    let has_background = cell.bg != Color::Named(NamedColor::Background);
    let is_decorated = cell
        .flags
        .intersects(Flags::INVERSE | Flags::ALL_UNDERLINES | Flags::STRIKEOUT);
    is_empty && !has_background && !is_decorated
}

fn snapshot_cell(cell: &TerminalCell, changed_colours: &Colors) -> Cell {
    Cell {
        character: visible_character(cell),
        combining_characters: cell
            .zerowidth()
            .filter(|characters| !characters.is_empty())
            .map(|characters| characters.iter().collect::<String>().into()),
        width: cell_width(cell.flags),
        style: cell_style(cell, changed_colours),
    }
}

fn visible_character(cell: &TerminalCell) -> char {
    if cell.c.is_control() {
        return ' ';
    }
    cell.c
}

const fn cell_width(flags: Flags) -> CellWidth {
    if flags.contains(Flags::WIDE_CHAR) {
        return CellWidth::Double;
    }
    if flags.contains(Flags::WIDE_CHAR_SPACER) {
        return CellWidth::CoveredByPrevious;
    }
    CellWidth::Single
}

fn cell_style(cell: &TerminalCell, changed_colours: &Colors) -> CellStyle {
    let colours = shown_colours(cell, changed_colours);
    CellStyle {
        foreground: colours.foreground,
        background: colours.background,
        is_bold: cell.flags.contains(Flags::BOLD),
        is_faint: cell.flags.contains(Flags::DIM) || is_dim_colour(cell.fg),
        is_italic: cell.flags.contains(Flags::ITALIC),
        is_struck_through: cell.flags.contains(Flags::STRIKEOUT),
        underline: underline(cell, changed_colours),
    }
}

#[derive(Clone, Copy)]
struct ShownColours {
    foreground: CellColour,
    background: CellColour,
}

fn shown_colours(cell: &TerminalCell, changed_colours: &Colors) -> ShownColours {
    let mut colours = ShownColours {
        foreground: snapshot_colour(cell.fg, changed_colours),
        background: snapshot_colour(cell.bg, changed_colours),
    };
    if cell.flags.contains(Flags::INVERSE) {
        std::mem::swap(&mut colours.foreground, &mut colours.background);
    }
    if cell.flags.contains(Flags::HIDDEN) {
        colours.foreground = colours.background;
    }
    colours
}

fn underline(cell: &TerminalCell, changed_colours: &Colors) -> Option<Underline> {
    let colour = cell
        .underline_color()
        .map(|colour| snapshot_colour(colour, changed_colours));
    underline_shape(cell.flags).map(|shape| Underline { shape, colour })
}

const fn underline_shape(flags: Flags) -> Option<UnderlineShape> {
    if flags.contains(Flags::DOUBLE_UNDERLINE) {
        return Some(UnderlineShape::Double);
    }
    if flags.contains(Flags::UNDERCURL) {
        return Some(UnderlineShape::Curly);
    }
    if flags.contains(Flags::DOTTED_UNDERLINE) {
        return Some(UnderlineShape::Dotted);
    }
    if flags.contains(Flags::DASHED_UNDERLINE) {
        return Some(UnderlineShape::Dashed);
    }
    if flags.contains(Flags::UNDERLINE) {
        return Some(UnderlineShape::Single);
    }
    None
}

fn snapshot_colour(colour: Color, changed_colours: &Colors) -> CellColour {
    match colour {
        Color::Spec(rgb) => exact_colour(rgb),
        Color::Named(name) => {
            changed_colours[name].map_or_else(|| CellColour::Role(role_of(name)), exact_colour)
        }
        Color::Indexed(number) => changed_colours[usize::from(number)]
            .map_or_else(|| numbered_colour(number), exact_colour),
    }
}

fn exact_colour(rgb: Rgb) -> CellColour {
    role_marked_by(rgb).map_or_else(
        || {
            CellColour::Exact(Colour {
                red: rgb.r,
                green: rgb.g,
                blue: rgb.b,
            })
        },
        CellColour::Role,
    )
}

fn numbered_colour(number: u8) -> CellColour {
    ansi_role(number).map_or(CellColour::Indexed(number), CellColour::Role)
}

const fn role_of(name: NamedColor) -> ColourRole {
    match name {
        NamedColor::Black | NamedColor::DimBlack => ColourRole::Black,
        NamedColor::Red | NamedColor::DimRed => ColourRole::Red,
        NamedColor::Green | NamedColor::DimGreen => ColourRole::Green,
        NamedColor::Yellow | NamedColor::DimYellow => ColourRole::Yellow,
        NamedColor::Blue | NamedColor::DimBlue => ColourRole::Blue,
        NamedColor::Magenta | NamedColor::DimMagenta => ColourRole::Magenta,
        NamedColor::Cyan | NamedColor::DimCyan => ColourRole::Cyan,
        NamedColor::White | NamedColor::DimWhite => ColourRole::White,
        NamedColor::BrightBlack => ColourRole::BrightBlack,
        NamedColor::BrightRed => ColourRole::BrightRed,
        NamedColor::BrightGreen => ColourRole::BrightGreen,
        NamedColor::BrightYellow => ColourRole::BrightYellow,
        NamedColor::BrightBlue => ColourRole::BrightBlue,
        NamedColor::BrightMagenta => ColourRole::BrightMagenta,
        NamedColor::BrightCyan => ColourRole::BrightCyan,
        NamedColor::BrightWhite => ColourRole::BrightWhite,
        NamedColor::Background => ColourRole::Background,
        NamedColor::Cursor => ColourRole::Cursor,
        NamedColor::Foreground | NamedColor::BrightForeground | NamedColor::DimForeground => {
            ColourRole::Foreground
        }
    }
}

const fn is_dim_colour(colour: Color) -> bool {
    matches!(
        colour,
        Color::Named(
            NamedColor::DimBlack
                | NamedColor::DimRed
                | NamedColor::DimGreen
                | NamedColor::DimYellow
                | NamedColor::DimBlue
                | NamedColor::DimMagenta
                | NamedColor::DimCyan
                | NamedColor::DimWhite
                | NamedColor::DimForeground
        )
    )
}
