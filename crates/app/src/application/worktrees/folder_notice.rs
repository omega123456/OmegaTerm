use std::path::{Path, PathBuf};

use gpui::Context;
use omegaterm_engine::contract::worktrees::{CreatedWorktree, RefusalReason, RefusedRepository};

use crate::application::pane_state::short_folder;
use crate::application::state::Application;

const HOOK_FAILED: &str = "The worktree is ready, but a git hook failed.";

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FolderNotice {
    HookFailed,
    FoldersGone(Vec<PathBuf>),
    RepositoryRefused(RefusedRepository),
}

impl FolderNotice {
    pub fn text(&self, home: &Path) -> String {
        match self {
            Self::HookFailed => HOOK_FAILED.into(),
            Self::FoldersGone(folders) => text_of_gone_folders(folders, home),
            Self::RepositoryRefused(refused) => text_of_refusal(refused, home),
        }
    }
}

fn text_of_gone_folders(folders: &[PathBuf], home: &Path) -> String {
    match folders {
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

fn text_of_refusal(refused: &RefusedRepository, home: &Path) -> String {
    let folder = short_folder(&refused.folder, home);
    match refused.reason {
        RefusalReason::LeadsToAnotherComputer => format!(
            "The folder {folder} leads to a repository on another computer. Its branch and \
             changes are not shown."
        ),
        RefusalReason::NamesAProgram => format!(
            "The settings of the repository {folder} name a program or another file. Its \
             changes are not shown."
        ),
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

    pub(in crate::application) fn note_refused_repository(
        &mut self,
        refused: &RefusedRepository,
        cx: &mut Context<Self>,
    ) {
        if self.shown_refusals.insert(refused.clone()) {
            self.show_folder_notice(FolderNotice::RepositoryRefused(refused.clone()), cx);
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
