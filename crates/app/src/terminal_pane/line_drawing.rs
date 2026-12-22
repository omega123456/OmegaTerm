use gpui::{Bounds, Pixels, Point, UnderlineStyle, Window, fill, point, px, size};
use omegaterm_engine::contract::snapshot::UnderlineShape;

use super::drawn_row::{DrawnLine, LineKind};
use super::grid::{RowSpan, TextGrid};

const DOTS_PER_DISTANCE: f32 = 2.0;
const DASH_LENGTH_IN_CELLS: f32 = 0.6;
const DASHES_PER_CELL: f32 = 1.0;

pub struct PlacedLine<'row> {
    pub span: RowSpan,
    pub line: &'row DrawnLine,
}

#[derive(Clone, Copy, Debug)]
struct Pattern {
    mark: Pixels,
    distance: Pixels,
}

pub fn paint(placed: &PlacedLine<'_>, grid: &TextGrid, window: &mut Window) {
    let cells = &placed.line.cells;
    let bounds = grid.cells(&placed.span);
    let stroke = grid.metrics.stroke;
    let rectangles = match placed.line.kind {
        LineKind::Strikethrough => vec![whole(
            line_below(bounds, grid.metrics.strikethrough_top),
            stroke,
        )],
        LineKind::Underline(UnderlineShape::Curly) => {
            let style = UnderlineStyle {
                thickness: stroke,
                color: Some(cells.colour),
                wavy: true,
            };
            let start = line_below(bounds, grid.metrics.underline_top).origin;
            window.paint_underline(start, bounds.size.width, &style);
            return;
        }
        LineKind::Underline(shape) => {
            underline(shape, line_below(bounds, grid.metrics.underline_top), grid)
        }
    };
    for rectangle in rectangles {
        window.paint_quad(fill(rectangle, cells.colour));
    }
}

fn line_below(mut bounds: Bounds<Pixels>, distance: Pixels) -> Bounds<Pixels> {
    bounds.origin.y += distance;
    bounds
}

fn whole(line: Bounds<Pixels>, stroke: Pixels) -> Bounds<Pixels> {
    Bounds::new(line.origin, size(line.size.width, stroke))
}

fn underline(shape: UnderlineShape, line: Bounds<Pixels>, grid: &TextGrid) -> Vec<Bounds<Pixels>> {
    let stroke = grid.metrics.stroke;
    let cell = grid.metrics.width;
    match shape {
        UnderlineShape::Single | UnderlineShape::Curly => vec![whole(line, stroke)],
        UnderlineShape::Double => {
            let second = line_below(line, stroke * 2.0);
            vec![whole(line, stroke), whole(second, stroke)]
        }
        UnderlineShape::Dotted => Pattern {
            mark: stroke,
            distance: stroke * DOTS_PER_DISTANCE,
        }
        .along(line, stroke),
        UnderlineShape::Dashed => Pattern {
            mark: cell * DASH_LENGTH_IN_CELLS,
            distance: cell * DASHES_PER_CELL,
        }
        .along(line, stroke),
    }
}

impl Pattern {
    fn along(self, line: Bounds<Pixels>, stroke: Pixels) -> Vec<Bounds<Pixels>> {
        let count = usize::from(px((line.size.width / self.distance).round()));
        let start = |number: usize| -> Point<Pixels> {
            point(line.left() + self.distance * number, line.top())
        };
        (0..count)
            .map(|number| Bounds::new(start(number), size(self.mark, stroke)))
            .collect()
    }
}
