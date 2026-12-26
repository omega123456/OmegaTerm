use crate::contract::identifiers::PaneId;
use crate::contract::layout::{LayoutPane, Split, SplitDirection, SplitTree};

pub const SMALLEST_SHARE: f64 = 0.12;
pub const EQUAL_SHARE: f64 = 0.5;
pub const MOST_NESTED_SPLITS: usize = 30;

const DIVIDER_STEP: f64 = 0.04;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Side {
    First,
    Second,
}

impl Edge {
    pub const ALL: [Self; 4] = [Self::Left, Self::Right, Self::Top, Self::Bottom];

    pub const fn direction(self) -> SplitDirection {
        match self {
            Self::Left | Self::Right => SplitDirection::SideBySide,
            Self::Top | Self::Bottom => SplitDirection::Stacked,
        }
    }

    pub const fn side(self) -> Side {
        match self {
            Self::Left | Self::Top => Side::First,
            Self::Right | Self::Bottom => Side::Second,
        }
    }

    const fn divider_step(self) -> f64 {
        match self.side() {
            Side::First => -DIVIDER_STEP,
            Side::Second => DIVIDER_STEP,
        }
    }
}

impl SplitTree {
    pub fn panes(&self) -> Vec<&LayoutPane> {
        match self {
            Self::Pane(pane) => vec![pane],
            Self::Split(split) => [split.first.panes(), split.second.panes()].concat(),
        }
    }

    pub fn pane_ids(&self) -> Vec<PaneId> {
        self.panes().into_iter().map(|pane| pane.id).collect()
    }

    pub fn pane(&self, id: PaneId) -> Option<&LayoutPane> {
        self.panes().into_iter().find(|pane| pane.id == id)
    }

    pub fn contains(&self, id: PaneId) -> bool {
        self.pane(id).is_some()
    }

    pub fn has_several_panes(&self) -> bool {
        matches!(self, Self::Split(_))
    }

    pub fn nested_splits(&self) -> usize {
        match self {
            Self::Pane(_) => 0,
            Self::Split(split) => {
                1 + split
                    .first
                    .nested_splits()
                    .max(split.second.nested_splits())
            }
        }
    }

    pub fn with_each_pane(&self, change: &impl Fn(&LayoutPane) -> LayoutPane) -> Self {
        match self {
            Self::Pane(pane) => Self::Pane(change(pane)),
            Self::Split(split) => split
                .with_sides(
                    split.first.with_each_pane(change),
                    split.second.with_each_pane(change),
                )
                .into(),
        }
    }

    pub fn with_changed_pane(&self, changed: &LayoutPane) -> Self {
        self.with_each_pane(&|pane| newer_version(pane, changed).clone())
    }

    pub fn with_pane_beside(&self, neighbour: Neighbour, added: &LayoutPane) -> Self {
        self.with_panes_beside(neighbour, &Self::Pane(added.clone()))
    }

    pub fn with_panes_beside(&self, neighbour: Neighbour, added: &Self) -> Self {
        match self {
            Self::Pane(pane) if pane.id == neighbour.pane => {
                self.split_at(neighbour.edge, added).into()
            }
            Self::Pane(_) => self.clone(),
            Self::Split(split) => split
                .with_sides(
                    split.first.with_panes_beside(neighbour, added),
                    split.second.with_panes_beside(neighbour, added),
                )
                .into(),
        }
    }

    pub fn with_panes_at(&self, edge: Edge, added: &Self) -> Self {
        let lanes = as_number(self.lanes_along(edge.direction()));
        let new_share = 1.0 / (lanes + 1.0);
        let first_share = match edge.side() {
            Side::First => new_share,
            Side::Second => 1.0 - new_share,
        };
        self.split_at(edge, added).with_share(first_share).into()
    }

    pub fn in_equal_parts(direction: SplitDirection, parts: Vec<Self>) -> Option<Self> {
        parts
            .into_iter()
            .rev()
            .zip(1..)
            .map(|(tree, parts_from_here)| PartOfRow {
                tree,
                share: 1.0 / as_number(parts_from_here),
            })
            .reduce(|after, part| PartOfRow {
                tree: Split::in_half(direction, part.tree, after.tree)
                    .with_share(part.share)
                    .into(),
                share: part.share,
            })
            .map(|row| row.tree)
    }

    fn lanes_along(&self, direction: SplitDirection) -> usize {
        match self {
            Self::Split(split) if split.direction == direction => {
                split.first.lanes_along(direction) + split.second.lanes_along(direction)
            }
            _ => 1,
        }
    }

    fn split_at(&self, edge: Edge, added: &Self) -> Split {
        let existing = self.clone();
        let added = added.clone();
        match edge.side() {
            Side::First => Split::in_half(edge.direction(), added, existing),
            Side::Second => Split::in_half(edge.direction(), existing, added),
        }
    }

    pub fn without_pane(&self, removed: PaneId) -> Option<Self> {
        let split = match self {
            Self::Pane(pane) => return (pane.id != removed).then(|| self.clone()),
            Self::Split(split) => split,
        };
        let first = split.first.without_pane(removed);
        let second = split.second.without_pane(removed);
        match (first, second) {
            (Some(first), Some(second)) => Some(split.with_sides(first, second).into()),
            (first, second) => first.or(second),
        }
    }

    pub fn with_equal_panes(&self) -> Self {
        match self {
            Self::Pane(_) => self.clone(),
            Self::Split(split) => {
                let first = split.first.with_equal_panes();
                let second = split.second.with_equal_panes();
                let equal = split.with_sides(first, second);
                equal.with_share(equal.first_part_of_panes()).into()
            }
        }
    }

    pub fn with_moved_divider(&self, pane: PaneId, towards: Edge) -> Option<Self> {
        let Self::Split(split) = self else {
            return None;
        };
        let side = split.side_with(pane)?;
        let changed_side = split.side(side).with_moved_divider(pane, towards);
        if let Some(changed_side) = changed_side {
            return Some(split.with_side(side, changed_side).into());
        }
        let is_its_divider = split.direction == towards.direction();
        let new_share = split.first_share + towards.divider_step();
        is_its_divider.then(|| split.with_share(new_share).into())
    }

    pub fn with_share_at(&self, divider: &[Side], share: f64) -> Self {
        let Self::Split(split) = self else {
            return self.clone();
        };
        let Some((side, rest)) = divider.split_first() else {
            return split.with_share(share).into();
        };
        let changed_side = split.side(*side).with_share_at(rest, share);
        split.with_side(*side, changed_side).into()
    }

    pub fn has_same_layout_as(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Pane(pane), Self::Pane(other)) => pane.id == other.id,
            (Self::Split(split), Self::Split(other)) => split.has_same_layout_as(other),
            _ => false,
        }
    }
}

impl From<Split> for SplitTree {
    fn from(split: Split) -> Self {
        Self::Split(Box::new(split))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Neighbour {
    pub pane: PaneId,
    pub edge: Edge,
}

fn newer_version<'pane>(pane: &'pane LayoutPane, changed: &'pane LayoutPane) -> &'pane LayoutPane {
    if pane.id == changed.id {
        return changed;
    }
    pane
}

struct PartOfRow {
    tree: SplitTree,
    share: f64,
}

impl Split {
    pub const fn side(&self, side: Side) -> &SplitTree {
        match side {
            Side::First => &self.first,
            Side::Second => &self.second,
        }
    }

    fn side_with(&self, pane: PaneId) -> Option<Side> {
        [Side::First, Side::Second]
            .into_iter()
            .find(|side| self.side(*side).contains(pane))
    }

    fn with_side(&self, side: Side, tree: SplitTree) -> Self {
        match side {
            Side::First => self.with_sides(tree, self.second.clone()),
            Side::Second => self.with_sides(self.first.clone(), tree),
        }
    }

    fn with_sides(&self, first: SplitTree, second: SplitTree) -> Self {
        let split = Self {
            direction: self.direction,
            first_share: self.first_share,
            first,
            second,
        };
        split.with_share(self.first_share)
    }

    fn with_share(&self, share: f64) -> Self {
        Self {
            first_share: self.allowed_share(share),
            ..self.clone()
        }
    }

    pub fn allowed_share(&self, share: f64) -> f64 {
        if !share.is_finite() {
            return EQUAL_SHARE;
        }
        let first_part = self.first_part_of_panes();
        let lowest = SMALLEST_SHARE.min(first_part);
        let highest = 1.0 - SMALLEST_SHARE.min(1.0 - first_part);
        share.max(lowest).min(highest)
    }

    fn first_part_of_panes(&self) -> f64 {
        let first = as_number(self.first.panes().len());
        let second = as_number(self.second.panes().len());
        first / (first + second)
    }

    fn has_same_layout_as(&self, other: &Self) -> bool {
        let has_same_divider = self.direction == other.direction
            && self.first_share.total_cmp(&other.first_share).is_eq();
        has_same_divider
            && self.first.has_same_layout_as(&other.first)
            && self.second.has_same_layout_as(&other.second)
    }
}

fn as_number(count: usize) -> f64 {
    u32::try_from(count).map_or(f64::MAX, f64::from)
}
