use std::ops::Range;

use gpui::{Bounds, Pixels, Point, Size, point, px, size};
use omegaterm_engine::contract::snapshot::{
    CellRange, GridPoint, PaneSize, PaneSnapshot, TextArea,
};

use crate::app_zoom::AppZoom;

use super::cell_metrics::CellMetrics;
use super::whole_pixels::on_device_pixels;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextGrid {
    pub bounds: Bounds<Pixels>,
    pub metrics: CellMetrics,
    pub scale_factor: f32,
    pub zoom: AppZoom,
    pub size: PaneSize,
    pub output_rows: usize,
    pub command_line_rows: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RowSpan {
    pub row: usize,
    pub columns: Range<usize>,
}

pub fn size_in(room: Size<Pixels>, metrics: &CellMetrics) -> PaneSize {
    PaneSize {
        columns: whole_cells(room.width, metrics.width).max(1),
        rows: whole_cells(room.height, metrics.height).max(1),
    }
}

fn whole_cells(room: Pixels, cell: Pixels) -> u16 {
    let cells = usize::from(px((room / cell).max(0.0)));
    u16::try_from(cells).unwrap_or(u16::MAX)
}

impl TextGrid {
    pub fn show(mut self, snapshot: &PaneSnapshot) -> Self {
        let command_line = snapshot.command_line.as_ref();
        self.output_rows = snapshot.output_rows.len();
        self.command_line_rows = command_line.map_or(0, |line| line.rows.len());
        self
    }

    pub fn row_origin(&self, row: usize) -> Point<Pixels> {
        let top = self.bounds.top() + self.metrics.height * row;
        point(self.bounds.left(), on_device_pixels(top, self.scale_factor))
    }

    pub fn cells(&self, span: &RowSpan) -> Bounds<Pixels> {
        let origin = self.row_origin(span.row);
        let left = self.column_edge(span.columns.start);
        let right = self.column_edge(span.columns.end);
        Bounds::new(
            point(left, origin.y),
            size(right - left, self.metrics.height),
        )
    }

    pub fn cell(&self, row: usize, column: usize) -> Bounds<Pixels> {
        self.cells(&RowSpan {
            row,
            columns: column..column + 1,
        })
    }

    fn column_edge(&self, column: usize) -> Pixels {
        let edge = self.bounds.left() + self.metrics.width * column;
        on_device_pixels(edge, self.scale_factor)
    }

    pub fn first_row_of(&self, area: TextArea) -> usize {
        match area {
            TextArea::Output => 0,
            TextArea::CommandLine => self.output_rows,
        }
    }

    pub fn row_of(&self, place: GridPoint) -> usize {
        self.first_row_of(place.area) + place.visible_row
    }

    pub fn place_at(&self, position: Point<Pixels>) -> GridPoint {
        let inside = position - self.bounds.origin;
        let last_column = usize::from(self.size.columns).saturating_sub(1);
        let last_row = usize::from(self.size.rows).saturating_sub(1);
        let column = whole_cells(inside.x, self.metrics.width);
        let row = usize::from(whole_cells(inside.y, self.metrics.height)).min(last_row);
        let area = self.area_of(row);
        GridPoint {
            area,
            visible_row: self.row_inside(area, row),
            column: usize::from(column).min(last_column),
        }
    }

    const fn area_of(&self, row: usize) -> TextArea {
        let has_command_line = self.command_line_rows > 0;
        if has_command_line && row >= self.output_rows {
            return TextArea::CommandLine;
        }
        TextArea::Output
    }

    fn row_inside(&self, area: TextArea, row: usize) -> usize {
        match area {
            TextArea::Output => row,
            TextArea::CommandLine => {
                (row - self.output_rows).min(self.command_line_rows.saturating_sub(1))
            }
        }
    }

    pub fn spans(&self, range: CellRange) -> Vec<RowSpan> {
        let columns = usize::from(self.size.columns);
        let rows = self.row_of(range.first)..=self.row_of(range.last);
        let mut spans: Vec<RowSpan> = rows
            .map(|row| RowSpan {
                row,
                columns: 0..columns,
            })
            .collect();
        if let Some(first) = spans.first_mut() {
            first.columns.start = range.first.column;
        }
        if let Some(last) = spans.last_mut() {
            last.columns.end = range.last.column + 1;
        }
        spans
    }
}
