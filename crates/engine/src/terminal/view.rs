use std::ops::RangeInclusive;
use std::sync::Arc;

use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::selection::SelectionRange;
use alacritty_terminal::term::search::Match;

use super::emulator::Emulator;
use super::search::Search;
use crate::contract::snapshot::{
    CellRange, Cursor, GridPoint, ScrollPosition, SearchResults, SnapshotRow, TextArea,
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ContentHeight {
    pub output_rows: usize,
    pub command_line_rows: usize,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Window {
    pub first_line: i32,
    pub output_rows: usize,
    pub first_command_line_row: usize,
    pub command_line_rows: usize,
    pub scroll: ScrollPosition,
}

pub struct WindowPlace {
    pub visible_rows: usize,
    pub history_lines: usize,
    pub lines_below: usize,
}

impl Window {
    pub fn new(place: &WindowPlace, content: ContentHeight) -> Self {
        let content_rows = content.output_rows + content.command_line_rows;
        let live_rows = content_rows.max(place.visible_rows);
        let total_lines = place.history_lines + live_rows;
        let lines_below = place.lines_below.min(total_lines - place.visible_rows);
        let lines_above = total_lines - place.visible_rows - lines_below;

        let output_end = place.history_lines + content.output_rows;
        let window_end = lines_above + place.visible_rows;
        let output_rows = output_end.min(window_end).saturating_sub(lines_above);
        let first_command_line_row = lines_above.saturating_sub(output_end);
        let command_line_end = window_end
            .saturating_sub(output_end)
            .min(content.command_line_rows);
        Self {
            first_line: signed(lines_above) - signed(place.history_lines),
            output_rows,
            first_command_line_row,
            command_line_rows: command_line_end.saturating_sub(first_command_line_row),
            scroll: ScrollPosition {
                total_lines,
                lines_below,
            },
        }
    }

    pub fn output_lines(&self) -> std::ops::Range<i32> {
        self.first_line..self.first_line + signed(self.output_rows)
    }

    pub fn line_of(&self, visible_row: usize) -> Line {
        let last_row = self.output_rows.saturating_sub(1);
        Line(self.first_line + signed(visible_row.min(last_row)))
    }

    pub fn output_cursor(&self, cursor: Cursor) -> Option<Cursor> {
        let row = signed(cursor.visible_row) - self.first_line;
        let visible_row = usize::try_from(row).ok()?;
        let is_visible = visible_row < self.output_rows;
        is_visible.then_some(Cursor {
            visible_row,
            ..cursor
        })
    }
}

fn signed(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}

#[derive(Clone, Copy, Debug)]
pub struct VisibleLines {
    pub area: TextArea,
    pub first_line: i32,
    pub rows: usize,
    pub columns: usize,
}

impl VisibleLines {
    pub fn cells(&self, found: &RangeInclusive<Point>) -> Option<CellRange> {
        let top = Line(self.first_line);
        let bottom = Line(self.first_line + signed(self.rows) - 1);
        let is_visible = *found.end() >= Point::new(top, Column(0)) && found.start().line <= bottom;
        if !is_visible {
            return None;
        }
        let first = (*found.start()).max(Point::new(top, Column(0)));
        let last_column = Column(self.columns.saturating_sub(1));
        let last = (*found.end()).min(Point::new(bottom, last_column));
        Some(CellRange {
            first: self.grid_point(first),
            last: self.grid_point(last),
        })
    }

    pub fn selected_cells(&self, selection: SelectionRange) -> Option<CellRange> {
        self.cells(&(selection.start..=selection.end))
    }

    pub fn search_results(&self, search: &Search) -> SearchResults {
        let visible = |found: &Match| self.cells(found);
        SearchResults {
            visible_matches: search.matches().iter().filter_map(visible).collect(),
            current_match: search.current_match().and_then(visible),
            current_number: search.current_number(),
            total: search.matches().len(),
        }
    }

    fn grid_point(&self, point: Point) -> GridPoint {
        GridPoint {
            area: self.area,
            visible_row: usize::try_from(point.line.0 - self.first_line).unwrap_or_default(),
            column: point.column.0,
        }
    }
}

#[derive(Default)]
pub struct OutputRows {
    drawn: Option<DrawnRows>,
}

struct DrawnRows {
    version: u64,
    lines: std::ops::Range<i32>,
    rows: Vec<Arc<SnapshotRow>>,
}

impl OutputRows {
    pub fn rows(&mut self, emulator: &mut Emulator, window: &Window) -> Vec<Arc<SnapshotRow>> {
        let lines = window.output_lines();
        let version = emulator.version();
        let is_unchanged = |drawn: &&DrawnRows| drawn.version == version && drawn.lines == lines;
        if let Some(drawn) = self.drawn.as_ref().filter(is_unchanged) {
            return drawn.rows.clone();
        }
        let rows = emulator.rows(lines.clone());
        self.drawn = Some(DrawnRows {
            version,
            lines,
            rows: rows.clone(),
        });
        rows
    }
}
