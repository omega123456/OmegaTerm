use gpui::SharedString;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::remote::{RepeatableLogin, ServerSplit};
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use super::state::Application;

pub(super) const NOT_REPEATABLE_NOTE: &str =
    "This login can't be repeated, so the new pane is on this computer.";

#[derive(Clone, Copy, Debug)]
pub struct ActionName {
    pub usual: &'static str,
    pub action: ShortcutAction,
}

impl ActionName {
    const fn can_follow_a_server(self) -> bool {
        matches!(
            self.action,
            ShortcutAction::SplitRight | ShortcutAction::SplitDown
        )
    }
}

impl Application {
    pub fn repeatable_login(&self, pane: Option<PaneId>) -> Option<&RepeatableLogin> {
        match self.pane(pane?)?.server_split.as_ref()? {
            ServerSplit::Repeats(login) => Some(login),
            ServerSplit::NotRepeatable => None,
        }
    }

    pub(super) fn has_login_that_can_not_be_repeated(&self, pane: PaneId) -> bool {
        let split = self
            .pane(pane)
            .and_then(|state| state.server_split.as_ref());
        split == Some(&ServerSplit::NotRepeatable)
    }

    pub fn shown_name(&self, name: ActionName, pane: Option<PaneId>) -> SharedString {
        let login = self
            .repeatable_login(pane)
            .filter(|_| name.can_follow_a_server());
        login.map_or_else(
            || name.usual.into(),
            |login| format!("{} on {}", name.usual, login.server).into(),
        )
    }
}
