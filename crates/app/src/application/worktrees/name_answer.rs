use std::path::{Path, PathBuf};

use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::worktrees::{StartingPoint, WorktreeEntry, WorktreeOverview};
use omegaterm_engine::worktrees::name_check::{NameCheck, NewFolder};

use crate::application::pane_state::short_folder;
use crate::application::state::Application;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NameStep {
    Refused,
    Make,
    Open(PathBuf),
    Show(PaneId),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NameAnswer {
    pub note: String,
    pub step: NameStep,
}

impl NameAnswer {
    pub fn to(name: &str, overview: &WorktreeOverview, application: &Application) -> Self {
        let name = name.trim();
        let home = application.home();
        match NameCheck::of(name, overview) {
            NameCheck::Empty => refused("Type a branch name."),
            NameCheck::Invalid => {
                refused("Use letters, numbers, dashes, dots, underscores or slashes.")
            }
            NameCheck::NewBranch(place) => Self {
                note: format!(
                    "{} {}",
                    start_text(&overview.start),
                    folder_text(name, &place, home)
                ),
                step: NameStep::Make,
            },
            NameCheck::ExistingBranch(place) => Self {
                note: format!(
                    "Uses the existing branch {name}. {}",
                    folder_text(name, &place, home)
                ),
                step: NameStep::Make,
            },
            NameCheck::ExistingWorktree(worktree) => to_worktree(&worktree, application),
            NameCheck::MainCheckout => to_main_checkout(name, overview, application),
            NameCheck::OnlyOnARemote => refused(format!(
                "This branch is only on the remote. Make a local one in a shell first: git branch {name} origin/{name}"
            )),
            NameCheck::DiffersInCapitals(branch) => refused(format!(
                "There is a branch {branch}. Names can't differ only in capitals."
            )),
            NameCheck::BesideABranch(branch) => refused(format!(
                "git can't keep this name beside the branch {branch}. Choose another name."
            )),
        }
    }
}

fn refused(note: impl Into<String>) -> NameAnswer {
    NameAnswer {
        note: note.into(),
        step: NameStep::Refused,
    }
}

fn shows(name: &str, pane: PaneId) -> NameAnswer {
    NameAnswer {
        note: format!("{name} is already open."),
        step: NameStep::Show(pane),
    }
}

fn to_worktree(worktree: &WorktreeEntry, application: &Application) -> NameAnswer {
    let open_panes = application.panes_in_working_copy(&worktree.folder);
    if let Some(pane) = open_panes.first() {
        return shows(&worktree.shown_name(), *pane);
    }
    if worktree.is_folder_missing {
        return refused(
            "The folder of this worktree is gone. Forget it in \"Clean up worktrees\" first.",
        );
    }
    let folder = short_folder(&worktree.folder, application.home());
    NameAnswer {
        note: format!("Opens the worktree you already have. Folder: {folder}"),
        step: NameStep::Open(worktree.folder.clone()),
    }
}

fn to_main_checkout(
    name: &str,
    overview: &WorktreeOverview,
    application: &Application,
) -> NameAnswer {
    let open_panes = application.panes_in_working_copy(&overview.place.main_folder);
    open_panes.first().map_or_else(
        || {
            refused(format!(
                "{name} belongs to the main folder. Choose another name."
            ))
        },
        |pane| shows(name, *pane),
    )
}

fn start_text(start: &StartingPoint) -> String {
    let name = &start.name;
    match start.changed_files {
        None | Some(0) => format!("Starts from {name}."),
        Some(1) => format!("Starts from {name}. Your uncommitted change stays in {name}."),
        Some(count) => {
            format!("Starts from {name}. Your {count} uncommitted changes stay in {name}.")
        }
    }
}

fn folder_text(branch: &str, place: &NewFolder, home: &Path) -> String {
    let folder = short_folder(&place.folder, home);
    if place.is_beside_a_taken_one {
        return format!("Folder: {folder}, because the usual folder for {branch} is taken.");
    }
    format!("Folder: {folder}")
}
