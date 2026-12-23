use std::ops::Range;

use gpui::{App, TextAlign, Window, fill};

use super::box_characters;
use super::box_lines::LineCell;
use super::drawn_row::DrawnRow;
use super::grid::{RowSpan, TextGrid};
use super::line_drawing::{self, PlacedLine};

pub struct PlacedRow<'pane> {
    pub grid: &'pane TextGrid,
    pub row: usize,
    pub first_column: usize,
    pub drawn: &'pane DrawnRow,
}

impl PlacedRow<'_> {
    pub fn paint_backgrounds(&self, window: &mut Window) {
        for cells in &self.drawn.backgrounds {
            let bounds = self.grid.cells(&self.span(&cells.columns));
            window.paint_quad(fill(bounds, cells.colour));
        }
    }

    pub fn paint_contents(&self, window: &mut Window, cx: &mut App) {
        self.paint_shapes(window);
        self.paint_texts(window, cx);
        for line in &self.drawn.lines {
            let placed = PlacedLine {
                span: self.span(&line.cells.columns),
                line,
            };
            line_drawing::paint(&placed, self.grid, window);
        }
    }

    fn paint_shapes(&self, window: &mut Window) {
        for shape in &self.drawn.shapes {
            let cell = LineCell {
                bounds: self.grid.cell(self.row, self.first_column + shape.column),
                stroke: self.grid.metrics.stroke,
                scale_factor: self.grid.scale_factor,
            };
            box_characters::paint(shape, &cell, window);
        }
    }

    fn paint_texts(&self, window: &mut Window, cx: &mut App) {
        let mut origin = self.grid.row_origin(self.row);
        let left = origin.x;
        for text in &self.drawn.texts {
            origin.x = left + self.grid.metrics.width * (self.first_column + text.column);
            let height = self.grid.metrics.height;
            let painted = text
                .line
                .paint(origin, height, TextAlign::Left, None, window, cx);
            painted.unwrap_or_else(|problem| log::warn!("text was not drawn: {problem:#}"));
        }
    }

    fn span(&self, columns: &Range<usize>) -> RowSpan {
        RowSpan {
            row: self.row,
            columns: self.first_column + columns.start..self.first_column + columns.end,
        }
    }
}
