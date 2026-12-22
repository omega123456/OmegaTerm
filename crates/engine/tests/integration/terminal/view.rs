use alacritty_terminal::index::{Column, Line, Point};
use omegaterm_engine::contract::snapshot::{CellRange, GridPoint, TextArea};
use omegaterm_engine::terminal::view::{ContentHeight, VisibleLines, Window, WindowPlace};

const LIVE: WindowPlace = WindowPlace {
    visible_rows: 10,
    history_lines: 100,
    reading_from: None,
};

const fn content(output_rows: usize, command_line_rows: usize) -> ContentHeight {
    ContentHeight {
        output_rows,
        command_line_rows,
    }
}

#[test]
fn short_output_starts_at_the_top_of_the_live_screen() {
    let window = Window::new(&LIVE, content(3, 2));
    assert_eq!(window.output_lines(), 0..3);
    assert_eq!(window.command_line_rows, 2);
    assert_eq!(window.scroll.total_lines, 110);
}

#[test]
fn the_command_line_pushes_long_output_up() {
    let window = Window::new(&LIVE, content(10, 3));
    assert_eq!(window.output_lines(), 3..10);
    assert_eq!(window.command_line_rows, 3);
    assert_eq!(window.scroll.total_lines, 113);
}

#[test]
fn scrolling_up_moves_the_command_line_out_of_view() {
    let live = Window::new(&LIVE, content(10, 3));
    let scrolled = |lines_below| {
        let place = WindowPlace {
            reading_from: live.line_with_lines_below(lines_below),
            ..LIVE
        };
        Window::new(&place, content(10, 3))
    };
    let one_up = scrolled(1);
    assert_eq!(one_up.output_lines(), 2..10);
    assert_eq!(one_up.command_line_rows, 2);
    assert_eq!(one_up.scroll.lines_below, 1);

    let top = scrolled(usize::MAX);
    assert_eq!(top.output_lines(), -100..-90);
    assert_eq!(top.command_line_rows, 0);
    assert_eq!(top.scroll.lines_below, 103);
}

#[test]
fn a_tall_command_line_can_fill_the_window() {
    let window = Window::new(&LIVE, content(2, 10));
    assert_eq!(window.output_lines(), 2..2);
    assert_eq!(window.command_line_rows, 10);
}

#[test]
fn cell_ranges_are_cut_to_the_visible_lines() {
    let lines = VisibleLines {
        area: TextArea::Output,
        first_line: -5,
        rows: 10,
        columns: 80,
    };
    let point = |line, column| Point::new(Line(line), Column(column));
    let grid_point = |visible_row, column| GridPoint {
        area: TextArea::Output,
        visible_row,
        column,
    };
    assert_eq!(
        lines.cells(&(point(-9, 7)..=point(20, 3))),
        Some(CellRange {
            first: grid_point(0, 0),
            last: grid_point(9, 79),
        })
    );
    assert_eq!(lines.cells(&(point(-9, 7)..=point(-6, 3))), None);
    assert_eq!(lines.cells(&(point(5, 0)..=point(6, 3))), None);
}
