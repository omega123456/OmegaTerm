use std::path::{Path, PathBuf};

use gpui::Context;
use omegaterm_engine::contract::worktrees::CreatedWorktree;

use crate::application::pane_state::short_folder;
use crate::application::state::Application;

const HOOK_FAILED: &str = "The worktree is ready, but a git hook failed.";

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FolderNotice {
    HookFailed,
    FoldersGone(Vec<PathBuf>),
}

impl FolderNotice {
    pub fn text(&self, home: &Path) -> String {
        let folders = match self {
            Self::HookFailed => return HOOK_FAILED.into(),
            Self::FoldersGone(folders) => folders,
        };
        match folders.as_slice() {
            [folder] => {
                let folder = short_folder(folder, home);
                format!("The folder {folder} is gone. The pane opened in ~.")
            }
            several => format!(
                "{} folders are gone. Their panes opened in ~.",
                several.len()
            ),
        }
    }
}

impl Application {
    pub(in crate::application) fn note_missing_folders(
        &mut self,
        folders: Vec<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        let mut folders = folders;
        folders.sort();
        folders.dedup();
        if !folders.is_empty() {
            self.show_folder_notice(FolderNotice::FoldersGone(folders), cx);
        }
    }

    pub(super) fn note_failed_hook(&mut self, created: &CreatedWorktree, cx: &mut Context<Self>) {
        if created.has_hook_failed {
            self.show_folder_notice(FolderNotice::HookFailed, cx);
        }
    }

    fn show_folder_notice(&mut self, notice: FolderNotice, cx: &mut Context<Self>) {
        self.say(notice.text(&self.home), cx);
        self.strip.folder_notice = Some(notice);
        cx.notify();
    }

    pub(in crate::application) fn dismiss_folder_notice(&mut self, cx: &mut Context<Self>) {
        self.strip.folder_notice = None;
        cx.notify();
    }
}
