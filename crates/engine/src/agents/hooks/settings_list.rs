use serde_json::Value;

use super::hook_text::HookText;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HookChange {
    Add,
    Update,
    Remove,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ListProblem {
    Damaged,
    OtherShape,
}

pub(super) struct ListChange<'hook> {
    pub list: &'hook [String],
    pub entry: &'hook Value,
    pub text: &'hook HookText,
    pub change: HookChange,
}

impl ListChange<'_> {
    pub fn is_own(&self, entry: &Value) -> bool {
        entry == self.entry || self.text.is_in(&entry.to_string())
    }
}
