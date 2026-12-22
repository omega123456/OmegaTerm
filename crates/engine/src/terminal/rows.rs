use std::collections::HashSet;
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

#[derive(Default)]
pub struct SharedRows {
    rows: HashSet<Arc<SnapshotRow>>,
}

impl SharedRows {
    pub fn share(&self, row: SnapshotRow) -> Arc<SnapshotRow> {
        self.rows
            .get(&row)
            .cloned()
            .unwrap_or_else(|| Arc::new(row))
    }

    pub fn remember(&mut self, rows: &[Arc<SnapshotRow>]) {
        self.rows.clear();
        self.rows.extend(rows.iter().cloned());
    }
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
