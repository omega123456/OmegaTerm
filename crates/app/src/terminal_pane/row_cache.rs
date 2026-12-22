use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use gpui::Window;
use omegaterm_engine::contract::snapshot::SnapshotRow;

use super::drawn_row::{DrawnRow, RowLook};

struct RememberedRow {
    drawn: Rc<DrawnRow>,
    _keeps_address_in_use: Arc<SnapshotRow>,
}

#[derive(Default)]
pub struct RowCache {
    look: Option<RowLook>,
    rows: HashMap<*const SnapshotRow, RememberedRow>,
}

impl RememberedRow {
    fn new(row: &Arc<SnapshotRow>, drawn: DrawnRow) -> Self {
        Self {
            drawn: Rc::new(drawn),
            _keeps_address_in_use: Arc::clone(row),
        }
    }
}

impl RowCache {
    pub fn use_look(&mut self, look: &RowLook) {
        if self.look.as_ref() != Some(look) {
            self.look = Some(look.clone());
            self.rows.clear();
        }
    }

    pub fn prepare(&mut self, rows: &[&Arc<SnapshotRow>], window: &Window) -> Vec<Rc<DrawnRow>> {
        let Some(look) = &self.look else {
            return Vec::new();
        };
        for row in rows {
            let prepare = || RememberedRow::new(row, DrawnRow::prepare(row, look, window));
            self.rows.entry(Arc::as_ptr(row)).or_insert_with(prepare);
        }
        let addresses: HashSet<_> = rows.iter().map(|row| Arc::as_ptr(row)).collect();
        self.rows.retain(|address, _| addresses.contains(address));
        rows.iter()
            .map(|row| Rc::clone(&self.rows[&Arc::as_ptr(row)].drawn))
            .collect()
    }
}
