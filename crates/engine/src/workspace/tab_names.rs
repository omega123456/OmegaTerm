use crate::contract::identifiers::{PaneId, TabId};
use crate::contract::layout::{NameOrigin, Tab};
use crate::contract::shells::ShellId;

use super::state::Workspace;

const COPY_ENDING: &str = " copy";
const AUTOMATIC_NAMES_BESIDE_SHELLS: [&str; 2] = ["Terminal", "New agent"];

impl Workspace {
    pub fn with_renamed_tab(&self, tab: TabId, name: &str) -> Self {
        let name = name.trim();
        if name.is_empty() {
            return self.with_automatic_name(tab);
        }
        self.with_tab_change(tab, |tab| {
            tab.name = name.into();
            tab.name_origin = Some(NameOrigin::Person);
        })
    }

    fn with_automatic_name(&self, tab: TabId) -> Self {
        self.with_tab_change(tab, |tab| {
            tab.name_origin = Some(NameOrigin::Automatic);
        })
    }

    pub fn with_automatic_names(&self, name_of: impl Fn(PaneId) -> Option<String>) -> Self {
        let mut next = self.clone();
        let tabs = next.layout.tabs.iter_mut();
        for tab in tabs.filter(|tab| tab.has_automatic_name()) {
            let name_until_now = std::mem::take(&mut tab.name);
            tab.name = name_of(tab.focused_pane).unwrap_or(name_until_now);
        }
        next
    }
}

impl Tab {
    pub fn has_automatic_name(&self) -> bool {
        self.name_origin() == NameOrigin::Automatic
    }

    pub(super) fn name_origin(&self) -> NameOrigin {
        self.name_origin
            .unwrap_or_else(|| origin_in_old_files(&self.name))
    }

    pub(super) fn name_for_a_copy(&self) -> String {
        if self.has_automatic_name() {
            return self.name.clone();
        }
        copied_name(&self.name)
    }
}

pub(super) fn copied_name(name: &str) -> String {
    format!("{name}{COPY_ENDING}")
}

fn origin_in_old_files(name: &str) -> NameOrigin {
    let first_name = name.trim_end_matches(COPY_ENDING);
    let was_given_by_itself =
        AUTOMATIC_NAMES_BESIDE_SHELLS.contains(&first_name) || ShellId::is_label(first_name);
    if was_given_by_itself {
        return NameOrigin::Automatic;
    }
    NameOrigin::Person
}
