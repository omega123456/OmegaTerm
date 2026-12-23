use gpui::{BorderStyle, Bounds, Hsla, Pixels, Window, fill, outline, px, size};
use omegaterm_engine::contract::settings::CursorShape;
use omegaterm_engine::contract::snapshot::{CellWidth, Cursor, PaneSnapshot, TextArea};

use crate::app_zoom::AppZoom;

use super::grid::{RowSpan, TextGrid};

const LINE_THICKNESS: Pixels = px(2.0);
const OUTLINE_THICKNESS: Pixels = px(1.5);
const BLOCK_OPACITY: f32 = 0.55;
const OPACITY_WITHOUT_FOCUS: f32 = 0.45;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawnCursor {
    pub cell: Bounds<Pixels>,
    pub shape: CursorShape,
    zoom: AppZoom,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CursorPlace {
    pub row: usize,
    pub cursor: Cursor,
}

pub fn cursor_place(snapshot: &PaneSnapshot, grid: &TextGrid) -> Option<CursorPlace> {
    let command_line = snapshot.command_line.as_ref();
    let in_command_line = command_line.and_then(|line| line.cursor);
    let place = |cursor: Cursor, area: TextArea| CursorPlace {
        row: grid.first_row_of(area) + cursor.visible_row,
        cursor,
    };
    in_command_line
        .map(|cursor| place(cursor, TextArea::CommandLine))
        .or_else(|| {
            snapshot
                .output_cursor
                .map(|cursor| place(cursor, TextArea::Output))
        })
}

impl DrawnCursor {
    pub fn new(place: CursorPlace, grid: &TextGrid, usual_shape: CursorShape) -> Self {
        let CursorPlace { row, cursor } = place;
        Self {
            cell: grid.cells(&RowSpan {
                row,
                columns: cursor.column..cursor.column + 1,
            }),
            shape: cursor.requested_shape.unwrap_or(usual_shape),
            zoom: grid.zoom,
        }
    }

    pub fn on_cell_of(mut self, width: CellWidth) -> Self {
        if width == CellWidth::Double {
            self.cell.size.width *= 2.0;
        }
        self
    }

    pub fn paint(&self, colour: Hsla, window: &mut Window) {
        let Bounds {
            origin,
            size: whole,
        } = self.cell;
        let thickness = self.zoom.enlarge(LINE_THICKNESS);
        let bottom_line = Bounds::new(
            self.cell.bottom_left() - gpui::point(px(0.0), thickness),
            size(whole.width, thickness),
        );
        let left_line = Bounds::new(origin, size(thickness, whole.height));
        window.paint_quad(match self.shape {
            CursorShape::Bar => fill(left_line, colour),
            CursorShape::Block => fill(self.cell, colour.opacity(BLOCK_OPACITY)),
            CursorShape::Underline => fill(bottom_line, colour),
            CursorShape::Hollow => outline(self.cell, colour, BorderStyle::Solid)
                .border_widths(self.zoom.enlarge(OUTLINE_THICKNESS)),
        });
    }
}

pub fn cursor_colour(colour: Hsla, has_focus: bool) -> Hsla {
    if has_focus {
        return colour;
    }
    colour.opacity(OPACITY_WITHOUT_FOCUS)
}
