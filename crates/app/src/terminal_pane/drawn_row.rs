use std::ops::Range;
use std::sync::Arc;

use gpui::{Font, FontStyle, FontWeight, Hsla, ShapedLine, SharedString, TextRun, Window};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::ColourPalette;
use omegaterm_engine::contract::snapshot::{
    Cell, CellColour, CellStyle, CellWidth, SnapshotRow, UnderlineShape,
};

use super::box_characters;
use super::cell_colours::cell_colour;
use super::cell_metrics::CellMetrics;
use super::whole_pixels::letters_in_their_cells;

const FAINT_OPACITY: f32 = 0.6;
const LAST_EVENLY_SPACED_CHARACTER: char = '\u{52f}';
const BLANK: char = ' ';

#[derive(Clone, Debug, PartialEq)]
pub struct RowLook {
    pub font: Font,
    pub palette: Arc<ColourPalette>,
    pub metrics: CellMetrics,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ColouredCells {
    pub columns: Range<usize>,
    pub colour: Hsla,
}

pub struct PlacedText {
    pub column: usize,
    pub line: ShapedLine,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedShape {
    pub column: usize,
    pub character: char,
    pub colour: Hsla,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LineKind {
    Underline(UnderlineShape),
    Strikethrough,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DrawnLine {
    pub kind: LineKind,
    pub cells: ColouredCells,
}

#[derive(Default)]
pub struct DrawnRow {
    pub backgrounds: Vec<ColouredCells>,
    pub texts: Vec<PlacedText>,
    pub shapes: Vec<PlacedShape>,
    pub lines: Vec<DrawnLine>,
}

struct OpenText {
    column: usize,
    text: String,
    runs: Vec<TextRun>,
}

struct RowDrawing<'row> {
    look: &'row RowLook,
    window: &'row Window,
    drawn: DrawnRow,
    open_text: Option<OpenText>,
}

impl DrawnRow {
    pub fn prepare(row: &SnapshotRow, look: &RowLook, window: &Window) -> Self {
        let mut drawing = RowDrawing {
            look,
            window,
            drawn: Self::default(),
            open_text: None,
        };
        for (column, cell) in row.cells.iter().enumerate() {
            drawing.add_cell(column, cell);
        }
        drawing.close_text();
        drawing.drawn
    }
}

impl RowDrawing<'_> {
    fn add_cell(&mut self, column: usize, cell: &Cell) {
        if cell.width == CellWidth::CoveredByPrevious {
            return;
        }
        let columns = column..column + columns_of(cell.width);
        self.add_background(columns.clone(), cell.style);
        self.add_lines(&columns, cell.style);
        self.add_character(column, cell);
    }

    fn add_background(&mut self, columns: Range<usize>, style: CellStyle) {
        if style.background == CellColour::Role(ColourRole::Background) {
            return;
        }
        let colour = self.colour(style.background);
        let cells = ColouredCells { columns, colour };
        match self.drawn.backgrounds.last_mut() {
            Some(last) if last.is_continued_by(&cells) => last.columns.end = cells.columns.end,
            _ => self.drawn.backgrounds.push(cells),
        }
    }

    fn add_lines(&mut self, columns: &Range<usize>, style: CellStyle) {
        let text_colour = self.text_colour(style);
        if let Some(underline) = style.underline {
            let own_colour = underline.colour.map(|colour| self.colour(colour));
            self.add_line(DrawnLine {
                kind: LineKind::Underline(underline.shape),
                cells: ColouredCells {
                    columns: columns.clone(),
                    colour: own_colour.unwrap_or(text_colour),
                },
            });
        }
        if style.is_struck_through {
            self.add_line(DrawnLine {
                kind: LineKind::Strikethrough,
                cells: ColouredCells {
                    columns: columns.clone(),
                    colour: text_colour,
                },
            });
        }
    }

    fn add_line(&mut self, line: DrawnLine) {
        let same_kind = self
            .drawn
            .lines
            .iter_mut()
            .rev()
            .find(|earlier| earlier.kind == line.kind);
        match same_kind {
            Some(earlier) if earlier.cells.is_continued_by(&line.cells) => {
                earlier.cells.columns.end = line.cells.columns.end;
            }
            _ => self.drawn.lines.push(line),
        }
    }

    fn add_character(&mut self, column: usize, cell: &Cell) {
        if box_characters::is_drawn_directly(cell.character) {
            self.close_text();
            self.drawn.shapes.push(PlacedShape {
                column,
                character: cell.character,
                colour: self.text_colour(cell.style),
            });
            return;
        }
        if is_evenly_spaced(cell) {
            self.add_to_open_text(column, cell);
            return;
        }
        self.close_text();
        self.add_to_open_text(column, cell);
        self.close_text();
    }

    fn add_to_open_text(&mut self, column: usize, cell: &Cell) {
        let is_leading_blank = self.open_text.is_none() && cell.character == BLANK;
        if is_leading_blank {
            return;
        }
        let run = self.text_run(cell);
        let open = self.open_text.get_or_insert_with(|| OpenText {
            column,
            text: String::new(),
            runs: Vec::new(),
        });
        open.text.push(cell.character);
        open.text
            .push_str(cell.combining_characters.as_deref().unwrap_or_default());
        match open.runs.last_mut() {
            Some(last) if last.font == run.font && last.color == run.color => last.len += run.len,
            _ => open.runs.push(run),
        }
    }

    fn close_text(&mut self) {
        let Some(open) = self.open_text.take() else {
            return;
        };
        let metrics = &self.look.metrics;
        let has_one_character = open.runs.len() == 1 && open.text.chars().count() == 1;
        let fixed_width = (!has_one_character).then_some(metrics.width);
        let line = self.window.text_system().shape_line(
            SharedString::from(open.text),
            metrics.font_size,
            &open.runs,
            fixed_width,
        );
        self.drawn.texts.push(PlacedText {
            column: open.column,
            line: letters_in_their_cells(line, metrics.width),
        });
    }

    fn text_run(&self, cell: &Cell) -> TextRun {
        let combining_length = cell.combining_characters.as_deref().map_or(0, str::len);
        TextRun {
            len: cell.character.len_utf8() + combining_length,
            font: self.font(cell.style),
            color: self.text_colour(cell.style),
            background_color: None,
            underline: None,
            strikethrough: None,
        }
    }

    fn font(&self, style: CellStyle) -> Font {
        let mut font = self.look.font.clone();
        if style.is_bold {
            font.weight = FontWeight::BOLD;
        }
        if style.is_italic {
            font.style = FontStyle::Italic;
        }
        font
    }

    fn colour(&self, colour: CellColour) -> Hsla {
        cell_colour(&self.look.palette, colour)
    }

    fn text_colour(&self, style: CellStyle) -> Hsla {
        let colour = self.colour(style.foreground);
        if style.is_faint {
            return colour.opacity(FAINT_OPACITY);
        }
        colour
    }
}

impl ColouredCells {
    fn is_continued_by(&self, next: &Self) -> bool {
        self.columns.end == next.columns.start && self.colour == next.colour
    }
}

const fn columns_of(width: CellWidth) -> usize {
    match width {
        CellWidth::Double => 2,
        CellWidth::Single | CellWidth::CoveredByPrevious => 1,
    }
}

fn is_evenly_spaced(cell: &Cell) -> bool {
    let is_common_character = cell.character <= LAST_EVENLY_SPACED_CHARACTER;
    let is_alone = cell.combining_characters.is_none();
    is_common_character && is_alone && cell.width == CellWidth::Single
}
