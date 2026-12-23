use std::rc::Rc;
use std::sync::Arc;

use gpui::{App, CursorStyle, Hitbox, Hsla, Window, fill};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::snapshot::{CellWidth, MouseReporting, UnderlineShape};

use super::cell_colours::role_colour;
use super::cell_metrics::{CellMetrics, terminal_font};
use super::composition::Composition;
use super::cursor::{CursorPlace, DrawnCursor, cursor_colour, cursor_place};
use super::drawn_row::{ColouredCells, DrawnLine, DrawnRow, LineKind, RowLook};
use super::grid::{RowSpan, TextGrid, size_in};
use super::highlights::{self, Highlight, highlights, rows_of_current_match};
use super::line_drawing::{self, PlacedLine};
use super::pane::TerminalPane;
use super::placed_row::PlacedRow;
use super::scrollbar::Scrollbar;

pub struct PreparedPane {
    canvas: Canvas,
    pub hitbox: Hitbox,
    pointer_style: CursorStyle,
    background: Hsla,
    rows: Vec<Rc<DrawnRow>>,
    highlights: Vec<Highlight>,
    link_lines: Vec<DrawnLineOnRow>,
    cursor: Option<ColouredCursor>,
    composition: Option<PreparedComposition>,
    scrollbar: Option<Scrollbar>,
}

struct Canvas {
    grid: TextGrid,
    look: RowLook,
}

struct DrawnLineOnRow {
    row: usize,
    line: DrawnLine,
}

struct ColouredCursor {
    cursor: DrawnCursor,
    colour: Hsla,
}

struct PreparedComposition {
    drawn: DrawnRow,
    covered: RowSpan,
    background: Hsla,
}

impl Canvas {
    fn new(pane: &TerminalPane, hitbox: &Hitbox, window: &Window) -> Self {
        let settings = &pane.look.settings.look;
        let metrics = CellMetrics::measure(settings, window);
        let text_bounds = hitbox.bounds.inset(pane.padding());
        let grid = TextGrid {
            bounds: text_bounds,
            metrics,
            scale_factor: window.scale_factor(),
            zoom: pane.zoom(),
            size: size_in(text_bounds.size, &metrics),
            output_rows: 0,
            command_line_rows: 0,
        };
        Self {
            grid: grid.show(&pane.snapshot),
            look: RowLook {
                font: terminal_font(settings),
                palette: Arc::clone(&pane.look.palette),
                metrics,
            },
        }
    }

    fn colour(&self, role: ColourRole) -> Hsla {
        role_colour(&self.look.palette, role)
    }
}

impl TerminalPane {
    pub(super) fn prepare_drawing(&mut self, hitbox: Hitbox, window: &Window) -> PreparedPane {
        let canvas = Canvas::new(self, &hitbox, window);
        self.drawing.pane_bounds = hitbox.bounds;
        self.use_grid(canvas.grid);

        let background = canvas.colour(ColourRole::Background);
        PreparedPane {
            rows: self.prepare_rows(&canvas, window),
            highlights: highlights(&self.snapshot, &canvas.grid, &canvas.look.palette),
            link_lines: self.link_lines(&canvas),
            cursor: self.prepare_cursor(&canvas, window),
            composition: self.prepare_composition(&canvas, window),
            scrollbar: self.shown_scrollbar(),
            background: background.opacity(self.background_opacity()),
            pointer_style: self.pointer_style(),
            canvas,
            hitbox,
        }
    }

    fn prepare_rows(&mut self, canvas: &Canvas, window: &Window) -> Vec<Rc<DrawnRow>> {
        let command_line_rows = self
            .snapshot
            .command_line
            .iter()
            .flat_map(|line| line.rows.iter());
        let output_rows = self.snapshot.output_rows.iter();
        let rows: Vec<_> = output_rows.chain(command_line_rows).collect();
        self.drawing.rows.use_look(&canvas.look);
        let mut drawn_rows = self.drawing.rows.prepare(&rows, window);
        for recoloured in rows_of_current_match(&self.snapshot, &canvas.grid) {
            let drawn = DrawnRow::prepare(&recoloured.content, &canvas.look, window);
            drawn_rows[recoloured.row] = Rc::new(drawn);
        }
        drawn_rows
    }

    fn link_lines(&self, canvas: &Canvas) -> Vec<DrawnLineOnRow> {
        let spans = self
            .links
            .found()
            .map_or_else(Vec::new, |link| canvas.grid.spans(link.range));
        let ink = canvas.colour(ColourRole::Foreground);
        spans
            .into_iter()
            .map(|span| DrawnLineOnRow {
                row: span.row,
                line: DrawnLine {
                    kind: LineKind::Underline(UnderlineShape::Single),
                    cells: ColouredCells {
                        columns: span.columns,
                        colour: ink,
                    },
                },
            })
            .collect()
    }

    fn prepare_cursor(&self, canvas: &Canvas, window: &Window) -> Option<ColouredCursor> {
        let mut place = cursor_place(&self.snapshot, &canvas.grid)?;
        place.cursor.column += self
            .composition()
            .map_or(0, Composition::columns_before_cursor);
        let usual_shape = self.look.settings.look.cursor;
        let colour = canvas.colour(ColourRole::Cursor);
        Some(ColouredCursor {
            cursor: DrawnCursor::new(place, &canvas.grid, usual_shape)
                .on_cell_of(self.width_under(place)),
            colour: cursor_colour(colour, self.has_keyboard(window)),
        })
    }

    fn width_under(&self, place: CursorPlace) -> CellWidth {
        let rows_above = self.snapshot.output_rows.len();
        let command_line = self.snapshot.command_line.as_ref();
        let row = match place.row.checked_sub(rows_above) {
            None => self.snapshot.output_rows.get(place.row),
            Some(row) => command_line.and_then(|line| line.rows.get(row)),
        };
        row.and_then(|row| row.cells.get(place.cursor.column))
            .map_or(CellWidth::Single, |cell| cell.width)
    }

    fn prepare_composition(&self, canvas: &Canvas, window: &Window) -> Option<PreparedComposition> {
        let composition = self.composition()?;
        let place = cursor_place(&self.snapshot, &canvas.grid)?;
        let first_column = place.cursor.column;
        let row = composition.row();
        Some(PreparedComposition {
            covered: RowSpan {
                row: place.row,
                columns: first_column..first_column + row.cells.len(),
            },
            drawn: DrawnRow::prepare(&row, &canvas.look, window),
            background: canvas.colour(ColourRole::Background),
        })
    }

    fn pointer_style(&self) -> CursorStyle {
        let is_on_scrollbar = self
            .shown_scrollbar()
            .is_some_and(|scrollbar| self.pointer.position.is_some_and(|at| scrollbar.covers(at)));
        if self.is_picking_colours {
            return CursorStyle::Crosshair;
        }
        if self.links.found().is_some() {
            return CursorStyle::PointingHand;
        }
        let gives_clicks_away = self.snapshot.modes.mouse != MouseReporting::Off;
        if is_on_scrollbar || gives_clicks_away {
            return CursorStyle::Arrow;
        }
        CursorStyle::IBeam
    }
}

impl PreparedPane {
    pub(super) fn paint(&self, window: &mut Window, cx: &mut App) {
        let grid = &self.canvas.grid;
        window.set_cursor_style(self.pointer_style, &self.hitbox);
        window.paint_quad(fill(self.hitbox.bounds, self.background));
        for (row, drawn) in self.rows.iter().enumerate() {
            self.placed_row(row, drawn).paint_backgrounds(window);
        }
        highlights::paint(&self.highlights, grid, window);
        if let Some(ColouredCursor { cursor, colour }) = &self.cursor {
            cursor.paint(*colour, window);
        }
        for (row, drawn) in self.rows.iter().enumerate() {
            self.placed_row(row, drawn).paint_contents(window, cx);
        }
        for DrawnLineOnRow { row, line } in &self.link_lines {
            let span = RowSpan {
                row: *row,
                columns: line.cells.columns.clone(),
            };
            line_drawing::paint(&PlacedLine { span, line }, grid, window);
        }
        if let Some(composition) = &self.composition {
            window.paint_quad(fill(
                grid.cells(&composition.covered),
                composition.background,
            ));
            let row = PlacedRow {
                first_column: composition.covered.columns.start,
                ..self.placed_row(composition.covered.row, &composition.drawn)
            };
            row.paint_contents(window, cx);
        }
        if let Some(scrollbar) = &self.scrollbar {
            scrollbar.paint(self.canvas.colour(ColourRole::Foreground), window);
        }
    }

    const fn placed_row<'row>(&'row self, row: usize, drawn: &'row DrawnRow) -> PlacedRow<'row> {
        PlacedRow {
            grid: &self.canvas.grid,
            row,
            first_column: 0,
            drawn,
        }
    }
}
