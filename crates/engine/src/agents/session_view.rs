use std::path::{Path, PathBuf};

use super::background::BackgroundAgents;
use super::background::shown::{ShownSession, Viewer};
use crate::contract::layout::PaneAgent;
use crate::worktrees::folder::real_folder;

#[derive(Debug, Default)]
pub(super) struct SessionView {
    has_left_first_session: bool,
    was_opened_elsewhere: Option<bool>,
    shown: Option<ShownSession>,
}

#[derive(Clone, Copy)]
pub(super) struct ViewSight<'pass> {
    pub(super) title: &'pass str,
    pub(super) shell_folder: Option<&'pass Path>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum ViewedFolder {
    OfTheShell,
    OfTheSession(PathBuf),
    Unknown,
}

impl SessionView {
    pub(super) const fn leave_first_session(&mut self) {
        self.has_left_first_session = true;
    }

    pub(super) fn follow(&mut self, background: &mut BackgroundAgents, viewer: Viewer<'_>) {
        self.has_left_first_session |= background.is_list_shown_in(viewer);
        if self.has_left_first_session {
            self.shown = background.session_named_by(viewer);
            return;
        }
        self.shown = background.session_first_shown_in(viewer);
    }

    pub(super) fn compare_with_shell(&mut self, shell_folder: Option<&Path>) {
        let folders = self.shown.as_ref().zip(shell_folder);
        if let Some((shown, shell_folder)) = folders {
            self.was_opened_elsewhere
                .get_or_insert_with(|| real_folder(&shown.folder) != real_folder(shell_folder));
        }
    }

    pub(super) fn agent_shown(&self, started: &PaneAgent) -> Option<PaneAgent> {
        if !self.has_left_first_session {
            return Some(started.clone());
        }
        let shown = self.shown.clone()?;
        Some(PaneAgent {
            conversation: Some(shown.conversation),
            background_session: Some(shown.session),
            ..started.clone()
        })
    }

    pub(super) fn folder_beside(&self, shell_folder: &Path) -> ViewedFolder {
        let was_opened_here = self.was_opened_elsewhere != Some(true);
        let is_told_by_the_shell = !self.has_left_first_session && was_opened_here;
        if is_told_by_the_shell && shell_folder.is_dir() {
            return ViewedFolder::OfTheShell;
        }
        self.shown.as_ref().map_or(ViewedFolder::Unknown, |shown| {
            ViewedFolder::OfTheSession(shown.folder.clone())
        })
    }
}
