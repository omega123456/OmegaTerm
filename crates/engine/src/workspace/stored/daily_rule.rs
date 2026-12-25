use std::path::Path;

use jiff::civil::Date;

use crate::contract::layout::{Layout, SplitTree, Tab};
use crate::contract::stored_layouts::Snapshot;

pub struct DailyRule<'rule> {
    pub newest: Option<&'rule Snapshot>,
    pub today: Date,
    pub home: &'rule Path,
}

impl DailyRule<'_> {
    pub fn wants(&self, layout: &Layout) -> bool {
        let Some(newest) = self.newest else {
            return !is_blank(layout, self.home);
        };
        let is_due = newest.taken.date() != self.today;
        is_due && !is_blank(layout, self.home) && !newest.layout.has_same_content_as(layout)
    }
}

fn is_blank(layout: &Layout, home: &Path) -> bool {
    match layout.tabs.as_slice() {
        [] => true,
        [only_tab] => layout.groups.is_empty() && is_untouched(only_tab, home),
        _ => false,
    }
}

fn is_untouched(tab: &Tab, home: &Path) -> bool {
    let is_plain = tab.has_automatic_name() && tab.icon.is_none() && tab.colors.is_empty();
    is_plain && matches!(&tab.splits, SplitTree::Pane(pane) if pane.folder == home)
}
