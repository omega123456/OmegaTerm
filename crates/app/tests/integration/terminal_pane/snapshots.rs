use std::sync::Arc;

use omegaterm_engine::contract::snapshot::{
    Cell, CellStyle, CellWidth, CommandLineSnapshot, Cursor, PaneSize, PaneSnapshot, SnapshotRow,
};
use unicode_width::UnicodeWidthChar as _;

const WIDE_COLUMNS: usize = 2;

pub fn styled_cells(text: &str, style: CellStyle) -> Vec<Cell> {
    text.chars()
        .flat_map(|character| cells_of(character, style))
        .collect()
}

fn cells_of(character: char, style: CellStyle) -> Vec<Cell> {
    let single = Cell {
        character,
        style,
        ..Cell::default()
    };
    if character.width() != Some(WIDE_COLUMNS) {
        return vec![single];
    }
    vec![
        Cell {
            width: CellWidth::Double,
            ..single
        },
        Cell {
            width: CellWidth::CoveredByPrevious,
            style,
            ..Cell::default()
        },
    ]
}

pub fn row_of(cells: Vec<Cell>) -> Arc<SnapshotRow> {
    Arc::new(SnapshotRow {
        cells,
        continues_on_next_row: false,
    })
}

pub fn row(text: &str) -> Arc<SnapshotRow> {
    row_of(styled_cells(text, CellStyle::default()))
}

pub fn output(rows: &[&str]) -> PaneSnapshot {
    PaneSnapshot {
        size: PaneSize::default(),
        output_rows: rows.iter().map(|text| row(text)).collect(),
        ..PaneSnapshot::default()
    }
}

pub fn output_and_command_line(rows: &[&str], command: &str) -> PaneSnapshot {
    PaneSnapshot {
        command_line: Some(CommandLineSnapshot {
            rows: vec![row(command)],
            cursor: Some(cursor_at(0, command.chars().count())),
            completions: None,
        }),
        ..output(rows)
    }
}

pub const fn cursor_at(visible_row: usize, column: usize) -> Cursor {
    Cursor {
        visible_row,
        column,
        requested_shape: None,
    }
}
