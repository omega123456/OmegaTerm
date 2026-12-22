use crate::contract::snapshot::PaneSize;

use super::areas::Area;

const ROUNDING_ERROR: f64 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellSpan {
    pub columns: f64,
    pub rows: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabRoom {
    pub whole_tab: CellSpan,
    pub lost_in_each_pane: CellSpan,
}

impl TabRoom {
    pub fn can_hold(self, area: Area) -> bool {
        let columns = self.whole_tab.columns * area.width - self.lost_in_each_pane.columns;
        let rows = self.whole_tab.rows * area.height - self.lost_in_each_pane.rows;
        let is_wide_enough = columns + ROUNDING_ERROR >= f64::from(PaneSize::SMALLEST.columns);
        let is_high_enough = rows + ROUNDING_ERROR >= f64::from(PaneSize::SMALLEST.rows);
        is_wide_enough && is_high_enough
    }
}
