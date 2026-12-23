use gpui::{Bounds, Pixels, Point, point};

use super::cell_metrics::on_device_pixels;

const FIRST_CHARACTER: char = '\u{2500}';
const LEFT_RIGHT_UP_DOWN: [&str; 128] = [
    "LL..", "HH..", "..LL", "..HH", "....", "....", "....", "....", "....", "....", "....", "....",
    ".L.L", ".H.L", ".L.H", ".H.H", "L..L", "H..L", "L..H", "H..H", ".LL.", ".HL.", ".LH.", ".HH.",
    "L.L.", "H.L.", "L.H.", "H.H.", ".LLL", ".HLL", ".LHL", ".LLH", ".LHH", ".HHL", ".HLH", ".HHH",
    "L.LL", "H.LL", "L.HL", "L.LH", "L.HH", "H.HL", "H.LH", "H.HH", "LL.L", "HL.L", "LH.L", "HH.L",
    "LL.H", "HL.H", "LH.H", "HH.H", "LLL.", "HLL.", "LHL.", "HHL.", "LLH.", "HLH.", "LHH.", "HHH.",
    "LLLL", "HLLL", "LHLL", "HHLL", "LLHL", "LLLH", "LLHH", "HLHL", "LHHL", "HLLH", "LHLH", "HHHL",
    "HHLH", "HLHH", "LHHH", "HHHH", "....", "....", "....", "....", "DD..", "..DD", ".D.L", ".L.D",
    ".D.D", "D..L", "L..D", "D..D", ".DL.", ".LD.", ".DD.", "D.L.", "L.D.", "D.D.", ".DLL", ".LDD",
    ".DDD", "D.LL", "L.DD", "D.DD", "DD.L", "LL.D", "DD.D", "DDL.", "LLD.", "DDD.", "DDLL", "LLDD",
    "DDDD", "....", "....", "....", "....", "....", "....", "....", "L...", "..L.", ".L..", "...L",
    "H...", "..H.", ".H..", "...H", "LH..", "..LH", "HL..", "..HL",
];
const NO_OFFSET: f32 = 0.0;
const HALF_STROKE_BACK: f32 = -0.5;
const ONE_STROKE_BACK: f32 = -1.0;
const ONE_STROKE_ON: f32 = 1.0;
const HEAVY_STROKES: f32 = 2.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Weight {
    None,
    Light,
    Heavy,
    Double,
}

impl Weight {
    const fn from_letter(letter: u8) -> Self {
        match letter {
            b'L' => Self::Light,
            b'H' => Self::Heavy,
            b'D' => Self::Double,
            _ => Self::None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Arms {
    left: Weight,
    right: Weight,
    up: Weight,
    down: Weight,
}

impl Arms {
    fn of(character: char) -> Option<Self> {
        let position = u32::from(character).checked_sub(u32::from(FIRST_CHARACTER))?;
        let letters = LEFT_RIGHT_UP_DOWN.get(usize::try_from(position).ok()?)?;
        let [left, right, up, down] = letters.as_bytes() else {
            return None;
        };
        Some(Self {
            left: Weight::from_letter(*left),
            right: Weight::from_letter(*right),
            up: Weight::from_letter(*up),
            down: Weight::from_letter(*down),
        })
    }
}

#[derive(Clone, Copy, Debug)]
struct Arm {
    weight: Weight,
    opposite: Weight,
    before: Weight,
    after: Weight,
}

#[derive(Clone, Copy, Debug)]
struct Stroke {
    sideways: f32,
    thickness: f32,
    start: f32,
}

impl Arm {
    fn strokes(self) -> Vec<Stroke> {
        match self.weight {
            Weight::None => Vec::new(),
            Weight::Light => vec![Stroke {
                sideways: NO_OFFSET,
                thickness: ONE_STROKE_ON,
                start: self.light_start(),
            }],
            Weight::Heavy => vec![Stroke {
                sideways: HALF_STROKE_BACK,
                thickness: HEAVY_STROKES,
                start: self.heavy_start(),
            }],
            Weight::Double => vec![
                Stroke {
                    sideways: ONE_STROKE_BACK,
                    thickness: ONE_STROKE_ON,
                    start: double_start(self.before, self.after),
                },
                Stroke {
                    sideways: ONE_STROKE_ON,
                    thickness: ONE_STROKE_ON,
                    start: double_start(self.after, self.before),
                },
            ],
        }
    }

    fn crosses(self, weight: Weight) -> bool {
        self.before == weight || self.after == weight
    }

    fn light_start(self) -> f32 {
        let is_between_double_lines = self.before == Weight::Double && self.after == Weight::Double;
        let ends_here = self.opposite == Weight::None;
        if is_between_double_lines && ends_here {
            return ONE_STROKE_ON;
        }
        if self.crosses(Weight::Double) && ends_here {
            return ONE_STROKE_BACK;
        }
        NO_OFFSET
    }

    fn heavy_start(self) -> f32 {
        if self.crosses(Weight::Heavy) {
            return HALF_STROKE_BACK;
        }
        NO_OFFSET
    }
}

fn double_start(near_side: Weight, far_side: Weight) -> f32 {
    if near_side == Weight::Double {
        return ONE_STROKE_ON;
    }
    if far_side == Weight::Double {
        return ONE_STROKE_BACK;
    }
    NO_OFFSET
}

#[derive(Clone, Copy, Debug)]
pub struct LineCell {
    pub bounds: Bounds<Pixels>,
    pub stroke: Pixels,
    pub scale_factor: f32,
}

impl LineCell {
    pub fn middle(&self) -> Point<Pixels> {
        let Bounds { origin, size } = self.bounds;
        point(
            self.snap(origin.x + (size.width - self.stroke) * 0.5),
            self.snap(origin.y + (size.height - self.stroke) * 0.5),
        )
    }

    pub fn snap(&self, length: Pixels) -> Pixels {
        on_device_pixels(length, self.scale_factor)
    }

    fn rightward(&self, stroke: Stroke) -> Bounds<Pixels> {
        let middle = self.middle();
        let top = self.snap(middle.y + self.stroke * stroke.sideways);
        Bounds::from_corners(
            point(self.snap(middle.x + self.stroke * stroke.start), top),
            point(self.bounds.right(), top + self.stroke * stroke.thickness),
        )
    }

    fn leftward(&self, stroke: Stroke) -> Bounds<Pixels> {
        let middle = self.middle();
        let top = self.snap(middle.y + self.stroke * stroke.sideways);
        let end = middle.x + self.stroke - self.stroke * stroke.start;
        Bounds::from_corners(
            point(self.bounds.left(), top),
            point(self.snap(end), top + self.stroke * stroke.thickness),
        )
    }

    fn downward(&self, stroke: Stroke) -> Bounds<Pixels> {
        let middle = self.middle();
        let left = self.snap(middle.x + self.stroke * stroke.sideways);
        Bounds::from_corners(
            point(left, self.snap(middle.y + self.stroke * stroke.start)),
            point(left + self.stroke * stroke.thickness, self.bounds.bottom()),
        )
    }

    fn upward(&self, stroke: Stroke) -> Bounds<Pixels> {
        let middle = self.middle();
        let left = self.snap(middle.x + self.stroke * stroke.sideways);
        let end = middle.y + self.stroke - self.stroke * stroke.start;
        Bounds::from_corners(
            point(left, self.bounds.top()),
            point(left + self.stroke * stroke.thickness, self.snap(end)),
        )
    }
}

pub fn joined_lines(character: char, cell: &LineCell) -> Option<Vec<Bounds<Pixels>>> {
    let arms = Arms::of(character)?;
    let left = Arm {
        weight: arms.left,
        opposite: arms.right,
        before: arms.up,
        after: arms.down,
    };
    let right = Arm {
        weight: arms.right,
        opposite: arms.left,
        ..left
    };
    let up = Arm {
        weight: arms.up,
        opposite: arms.down,
        before: arms.left,
        after: arms.right,
    };
    let down = Arm {
        weight: arms.down,
        opposite: arms.up,
        ..up
    };
    let leftward = left
        .strokes()
        .into_iter()
        .map(|stroke| cell.leftward(stroke));
    let rightward = right
        .strokes()
        .into_iter()
        .map(|stroke| cell.rightward(stroke));
    let upward = up.strokes().into_iter().map(|stroke| cell.upward(stroke));
    let downward = down
        .strokes()
        .into_iter()
        .map(|stroke| cell.downward(stroke));
    let rectangles: Vec<_> = leftward
        .chain(rightward)
        .chain(upward)
        .chain(downward)
        .collect();
    (!rectangles.is_empty()).then_some(rectangles)
}
