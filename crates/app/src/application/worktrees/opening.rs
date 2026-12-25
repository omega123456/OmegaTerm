use std::path::{Path, PathBuf};

use gpui::Context;
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::workspace::split_tree::Neighbour;
use omegaterm_engine::workspace::state::WorkspaceStep;
use omegaterm_engine::workspace::tabs::TabStart;
use omegaterm_engine::worktrees::folder::real_folder;

use crate::application::state::Application;

use super::making::{WorktreeSource, WorktreeSpot};

pub struct ReadyWorktree<'ready> {
    pub source: WorktreeSource,
    pub made_from: &'ready Path,
    pub folder: &'ready Path,
}

impl Application {
    pub(super) fn open_worktree(&mut self, ready: &ReadyWorktree<'_>, cx: &mut Context<Self>) {
        let step = match ready.source.spot {
            WorktreeSpot::Tab => self.tab_in(ready.source, ready.folder),
            WorktreeSpot::Beside(edge) => {
                let neighbour = Neighbour {
                    pane: ready.source.pane,
                    edge,
                };
                let start = self.same_place_in(ready);
                self.placement_beside(neighbour)
                    .and_then(|placement| self.workspace.split_pane_in(placement, &start))
                    .unwrap_or_else(|| self.tab_in(ready.source, &start))
            }
        };
        self.take_step_and_type(step, cx);
    }

    fn tab_in(&self, source: WorktreeSource, folder: &Path) -> WorkspaceStep {
        let tab = self.workspace.tab_holding(source.pane);
        let group = match tab {
            Some(tab) => tab.group,
            None => self.workspace.active_group(),
        };
        self.workspace.open_tab_in(&TabStart {
            shell: &self.shell_for_a_tab(source),
            folder,
            group,
        })
    }

    fn shell_for_a_tab(&self, source: WorktreeSource) -> ShellId {
        let default = self.workspace.default_shell();
        let is_in_linux = matches!(default, ShellId::Wsl(_));
        let shell_of_the_pane = self.pane(source.pane).map(|pane| &pane.shell);
        shell_of_the_pane
            .filter(|_| is_in_linux)
            .unwrap_or(default)
            .clone()
    }

    fn same_place_in(&self, ready: &ReadyWorktree<'_>) -> PathBuf {
        let folder = ready.folder;
        let Some(pane) = self.pane(ready.source.pane) else {
            return folder.into();
        };
        let current = real_folder(&pane.folder);
        current
            .strip_prefix(ready.made_from)
            .map(|inside| folder.join(inside))
            .ok()
            .filter(|place| place.is_dir())
            .unwrap_or_else(|| folder.into())
    }
}
