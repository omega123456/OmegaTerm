use gpui::{Bounds, Path, PathBuilder, Pixels, Point, Window, fill, point, px, size};

use super::box_lines::{LineCell, joined_lines};
use super::drawn_row::PlacedShape;

const EIGHTHS: f32 = 8.0;
const HALF: f32 = 0.5;
const DASH_SHARE: f32 = 0.6;
const HEAVY_STROKES: f32 = 2.0;
const DARK_SHADE: f32 = 0.75;
const MEDIUM_SHADE: f32 = 0.5;
const LIGHT_SHADE: f32 = 0.25;
const SOLID: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Part {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

const WHOLE_CELL: Part = Part {
    left: 0.0,
    top: 0.0,
    right: 1.0,
    bottom: 1.0,
};
const TOP_LEFT: Part = Part {
    right: HALF,
    bottom: HALF,
    ..WHOLE_CELL
};
const TOP_RIGHT: Part = Part {
    left: HALF,
    bottom: HALF,
    ..WHOLE_CELL
};
const BOTTOM_LEFT: Part = Part {
    right: HALF,
    top: HALF,
    ..WHOLE_CELL
};
const BOTTOM_RIGHT: Part = Part {
    left: HALF,
    top: HALF,
    ..WHOLE_CELL
};

#[derive(Clone, Copy, Debug)]
struct Dashes {
    count: usize,
    is_heavy: bool,
    is_vertical: bool,
}

#[derive(Clone, Copy, Debug)]
enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

pub const fn is_drawn_directly(character: char) -> bool {
    matches!(character, '\u{2500}'..='\u{259f}' | '\u{e0b0}'..='\u{e0b7}')
}

pub fn paint(shape: &PlacedShape, cell: &LineCell, window: &mut Window) {
    let fill_colour = shape.colour.opacity(shade(shape.character));
    for rectangle in rectangles(shape.character, cell) {
        window.paint_quad(fill(rectangle, fill_colour));
    }
    for path in paths(shape.character, cell) {
        window.paint_path(path, shape.colour);
    }
}

pub fn rectangles(character: char, cell: &LineCell) -> Vec<Bounds<Pixels>> {
    if let Some(dashes) = dashes(character) {
        return dash_rectangles(dashes, cell);
    }
    if let Some(lines) = joined_lines(character, cell) {
        return lines;
    }
    block_parts(character)
        .into_iter()
        .map(|part| part.inside(cell))
        .collect()
}

const fn shade(character: char) -> f32 {
    match character {
        '░' => LIGHT_SHADE,
        '▒' => MEDIUM_SHADE,
        '▓' => DARK_SHADE,
        _ => SOLID,
    }
}

impl Part {
    fn inside(self, cell: &LineCell) -> Bounds<Pixels> {
        let Bounds { origin, size } = cell.bounds;
        let corner = |across: f32, down: f32| {
            point(
                cell.snap(origin.x + size.width * across),
                cell.snap(origin.y + size.height * down),
            )
        };
        Bounds::from_corners(corner(self.left, self.top), corner(self.right, self.bottom))
    }

    const fn lower(eighths: f32) -> Self {
        Self {
            top: 1.0 - eighths / EIGHTHS,
            ..WHOLE_CELL
        }
    }

    const fn left(eighths: f32) -> Self {
        Self {
            right: eighths / EIGHTHS,
            ..WHOLE_CELL
        }
    }
}

fn block_parts(character: char) -> Vec<Part> {
    match character {
        '▀' => vec![TOP_LEFT, TOP_RIGHT],
        '▁' => vec![Part::lower(1.0)],
        '▂' => vec![Part::lower(2.0)],
        '▃' => vec![Part::lower(3.0)],
        '▄' => vec![Part::lower(4.0)],
        '▅' => vec![Part::lower(5.0)],
        '▆' => vec![Part::lower(6.0)],
        '▇' => vec![Part::lower(7.0)],
        '█' | '░' | '▒' | '▓' => vec![WHOLE_CELL],
        '▉' => vec![Part::left(7.0)],
        '▊' => vec![Part::left(6.0)],
        '▋' => vec![Part::left(5.0)],
        '▌' => vec![Part::left(4.0)],
        '▍' => vec![Part::left(3.0)],
        '▎' => vec![Part::left(2.0)],
        '▏' => vec![Part::left(1.0)],
        '▐' => vec![TOP_RIGHT, BOTTOM_RIGHT],
        '▔' => vec![Part {
            bottom: 1.0 / EIGHTHS,
            ..WHOLE_CELL
        }],
        '▕' => vec![Part {
            left: 1.0 - 1.0 / EIGHTHS,
            ..WHOLE_CELL
        }],
        _ => quadrants(character),
    }
}

fn quadrants(character: char) -> Vec<Part> {
    match character {
        '▖' => vec![BOTTOM_LEFT],
        '▗' => vec![BOTTOM_RIGHT],
        '▘' => vec![TOP_LEFT],
        '▙' => vec![TOP_LEFT, BOTTOM_LEFT, BOTTOM_RIGHT],
        '▚' => vec![TOP_LEFT, BOTTOM_RIGHT],
        '▛' => vec![TOP_LEFT, TOP_RIGHT, BOTTOM_LEFT],
        '▜' => vec![TOP_LEFT, TOP_RIGHT, BOTTOM_RIGHT],
        '▝' => vec![TOP_RIGHT],
        '▞' => vec![TOP_RIGHT, BOTTOM_LEFT],
        '▟' => vec![TOP_RIGHT, BOTTOM_LEFT, BOTTOM_RIGHT],
        _ => Vec::new(),
    }
}

const fn dashes(character: char) -> Option<Dashes> {
    let (count, is_heavy, is_vertical) = match character {
        '┄' => (3, false, false),
        '┅' => (3, true, false),
        '┆' => (3, false, true),
        '┇' => (3, true, true),
        '┈' => (4, false, false),
        '┉' => (4, true, false),
        '┊' => (4, false, true),
        '┋' => (4, true, true),
        '╌' => (2, false, false),
        '╍' => (2, true, false),
        '╎' => (2, false, true),
        '╏' => (2, true, true),
        _ => return None,
    };
    Some(Dashes {
        count,
        is_heavy,
        is_vertical,
    })
}

fn dash_rectangles(dashes: Dashes, cell: &LineCell) -> Vec<Bounds<Pixels>> {
    (0..dashes.count)
        .map(|number| dash_rectangle(dashes, cell, number))
        .collect()
}

fn dash_rectangle(dashes: Dashes, cell: &LineCell, number: usize) -> Bounds<Pixels> {
    let Bounds { origin, size: room } = cell.bounds;
    let middle = cell.middle();
    let thickness = dash_thickness(dashes, cell);
    if dashes.is_vertical {
        let step = room.height * (1.0 / count_as_length(dashes.count));
        let top = cell.snap(origin.y + step * number);
        return Bounds::new(point(middle.x, top), size(thickness, step * DASH_SHARE));
    }
    let step = room.width * (1.0 / count_as_length(dashes.count));
    let left = cell.snap(origin.x + step * number);
    Bounds::new(point(left, middle.y), size(step * DASH_SHARE, thickness))
}

fn dash_thickness(dashes: Dashes, cell: &LineCell) -> Pixels {
    if dashes.is_heavy {
        return cell.stroke * HEAVY_STROKES;
    }
    cell.stroke
}

fn count_as_length(count: usize) -> f32 {
    Pixels::from(count).as_f32()
}

fn paths(character: char, cell: &LineCell) -> Vec<Path> {
    let bounds = cell.bounds;
    let falling = [bounds.origin, bounds.bottom_right()];
    let rising = [bounds.bottom_left(), bounds.top_right()];
    let right_point = [bounds.origin, bounds.right_center(), bounds.bottom_left()];
    let left_point = [
        bounds.top_right(),
        bounds.left_center(),
        bounds.bottom_right(),
    ];
    let drawings = match character {
        '╭' => vec![rounded_corner(cell, Corner::TopLeft)],
        '╮' => vec![rounded_corner(cell, Corner::TopRight)],
        '╯' => vec![rounded_corner(cell, Corner::BottomRight)],
        '╰' => vec![rounded_corner(cell, Corner::BottomLeft)],
        '╱' => vec![open_line(cell, &rising)],
        '╲' => vec![open_line(cell, &falling)],
        '╳' => vec![open_line(cell, &rising), open_line(cell, &falling)],
        '\u{e0b0}' => vec![filled(&right_point)],
        '\u{e0b1}' => vec![open_line(cell, &right_point)],
        '\u{e0b2}' => vec![filled(&left_point)],
        '\u{e0b3}' => vec![open_line(cell, &left_point)],
        '\u{e0b4}' => vec![bulge(PathBuilder::fill(), right_point)],
        '\u{e0b5}' => vec![bulge(PathBuilder::stroke(cell.stroke), right_point)],
        '\u{e0b6}' => vec![bulge(PathBuilder::fill(), left_point)],
        '\u{e0b7}' => vec![bulge(PathBuilder::stroke(cell.stroke), left_point)],
        _ => Vec::new(),
    };
    drawings.into_iter().flatten().collect()
}

fn open_line(cell: &LineCell, points: &[Point<Pixels>]) -> Option<Path> {
    let mut line = PathBuilder::stroke(cell.stroke);
    line.add_polygon(points, false);
    line.build().ok()
}

fn filled(points: &[Point<Pixels>]) -> Option<Path> {
    let mut shape = PathBuilder::fill();
    shape.add_polygon(points, true);
    shape.build().ok()
}

fn bulge(mut drawing: PathBuilder, outline: [Point<Pixels>; 3]) -> Option<Path> {
    let [start, tip, end] = outline;
    drawing.move_to(start);
    drawing.curve_to(tip, point(tip.x, start.y));
    drawing.curve_to(end, point(tip.x, end.y));
    drawing.build().ok()
}

fn rounded_corner(cell: &LineCell, corner: Corner) -> Option<Path> {
    let half_stroke = cell.stroke * HALF;
    let middle = cell.middle() + point(half_stroke, half_stroke);
    let bounds = cell.bounds;
    let (side, end) = match corner {
        Corner::TopLeft => (bounds.right(), bounds.bottom()),
        Corner::TopRight => (bounds.left(), bounds.bottom()),
        Corner::BottomLeft => (bounds.right(), bounds.top()),
        Corner::BottomRight => (bounds.left(), bounds.top()),
    };
    let radius = (side - middle.x).abs().min((end - middle.y).abs());
    let bend = point(
        middle.x + radius * direction(side - middle.x),
        middle.y + radius * direction(end - middle.y),
    );
    let mut line = PathBuilder::stroke(cell.stroke);
    line.move_to(point(side, middle.y));
    line.line_to(point(bend.x, middle.y));
    line.curve_to(point(middle.x, bend.y), middle);
    line.line_to(point(middle.x, end));
    line.build().ok()
}

fn direction(distance: Pixels) -> f32 {
    if distance < px(0.0) {
        return -1.0;
    }
    1.0
}
