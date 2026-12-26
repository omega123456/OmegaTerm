use crate::contract::identifiers::PaneId;
use crate::contract::layout::{Split, SplitDirection, SplitTree};

use super::split_tree::{Edge, Side};

const ROUNDING_ERROR: f64 = 1e-9;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaneArea {
    pub pane: PaneId,
    pub area: Area,
}

struct Stretch {
    start: f64,
    end: f64,
}

impl Area {
    pub const WHOLE_TAB: Self = Self {
        left: 0.0,
        top: 0.0,
        width: 1.0,
        height: 1.0,
    };

    pub fn around(areas: impl IntoIterator<Item = Self>) -> Option<Self> {
        areas.into_iter().reduce(|one, other| {
            let left = one.left.min(other.left);
            let top = one.top.min(other.top);
            let right = one
                .position_of(Edge::Right)
                .max(other.position_of(Edge::Right));
            let bottom = one
                .position_of(Edge::Bottom)
                .max(other.position_of(Edge::Bottom));
            Self {
                left,
                top,
                width: right - left,
                height: bottom - top,
            }
        })
    }

    pub fn is_smaller_than(self, other: Self) -> bool {
        let is_narrower = self.width + ROUNDING_ERROR < other.width;
        let is_lower = self.height + ROUNDING_ERROR < other.height;
        is_narrower || is_lower
    }

    fn side_of(self, split: &Split, side: Side) -> Self {
        let share = split.first_share;
        match (split.direction, side) {
            (SplitDirection::SideBySide, Side::First) => Self {
                width: self.width * share,
                ..self
            },
            (SplitDirection::SideBySide, Side::Second) => Self {
                left: self.left + self.width * share,
                width: self.width * (1.0 - share),
                ..self
            },
            (SplitDirection::Stacked, Side::First) => Self {
                height: self.height * share,
                ..self
            },
            (SplitDirection::Stacked, Side::Second) => Self {
                top: self.top + self.height * share,
                height: self.height * (1.0 - share),
                ..self
            },
        }
    }

    fn position_of(self, edge: Edge) -> f64 {
        match edge {
            Edge::Left => self.left,
            Edge::Right => self.left + self.width,
            Edge::Top => self.top,
            Edge::Bottom => self.top + self.height,
        }
    }

    fn touches(self, other: Self, edge: Edge) -> bool {
        let gap = self.position_of(edge) - other.position_of(edge.opposite());
        gap.abs() < ROUNDING_ERROR && self.shared_length(other, edge) > ROUNDING_ERROR
    }

    fn shared_length(self, other: Self, edge: Edge) -> f64 {
        let own = self.stretch_along(edge);
        let others = other.stretch_along(edge);
        own.end.min(others.end) - own.start.max(others.start)
    }

    fn distance_from_middle(self, other: Self, edge: Edge) -> f64 {
        let own = self.stretch_along(edge);
        let middle = f64::midpoint(own.start, own.end);
        let others = other.stretch_along(edge);
        (others.start - middle).max(middle - others.end).max(0.0)
    }

    fn stretch_along(self, edge: Edge) -> Stretch {
        match edge.direction() {
            SplitDirection::SideBySide => Stretch {
                start: self.top,
                end: self.top + self.height,
            },
            SplitDirection::Stacked => Stretch {
                start: self.left,
                end: self.left + self.width,
            },
        }
    }
}

impl Edge {
    pub const fn opposite(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
            Self::Top => Self::Bottom,
            Self::Bottom => Self::Top,
        }
    }
}

impl SplitTree {
    pub fn pane_areas(&self) -> Vec<PaneArea> {
        self.pane_areas_within(Area::WHOLE_TAB)
    }

    pub fn area_of(&self, pane: PaneId) -> Option<Area> {
        self.pane_areas()
            .into_iter()
            .find(|candidate| candidate.pane == pane)
            .map(|found| found.area)
    }

    pub fn neighbour_of(&self, pane: PaneId, towards: Edge) -> Option<PaneId> {
        let own_area = self.area_of(pane)?;
        let distance =
            |candidate: &PaneArea| own_area.distance_from_middle(candidate.area, towards);
        self.pane_areas()
            .into_iter()
            .filter(|candidate| own_area.touches(candidate.area, towards))
            .min_by(|one, other| distance(one).total_cmp(&distance(other)))
            .map(|nearest| nearest.pane)
    }

    fn pane_areas_within(&self, area: Area) -> Vec<PaneArea> {
        match self {
            Self::Pane(pane) => vec![PaneArea {
                pane: pane.id,
                area,
            }],
            Self::Split(split) => [Side::First, Side::Second]
                .map(|side| {
                    split
                        .side(side)
                        .pane_areas_within(area.side_of(split, side))
                })
                .concat(),
        }
    }
}
