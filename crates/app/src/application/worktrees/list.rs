use std::path::Path;
use std::time::{Duration, Instant};

use gpui::Context;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::worktrees::{
    CheckedWorktree, RepositoryPlace, WorktreeContents, WorktreeEntry, WorktreeLock,
    WorktreeRequest, WorktreeState,
};

use crate::application::counted::counted;
use crate::application::events::ApplicationEvent;
use crate::application::state::Application;
use crate::application::whereabouts::Whereabouts;

use super::removing::RemovalTarget;

const OVERVIEW_COUNT_LIFETIME: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum ListVisibility {
    Shown,
    Suspended,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum CountFreshness {
    AwaitingCheck,
    CheckedAt(Instant),
    Invalidated,
}

impl CountFreshness {
    fn is_current(self) -> bool {
        match self {
            Self::CheckedAt(when) => when.elapsed() < OVERVIEW_COUNT_LIFETIME,
            Self::AwaitingCheck | Self::Invalidated => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct WorktreeList {
    pub place: RepositoryPlace,
    pub rows: Vec<WorktreeRow>,
    pub(super) visibility: ListVisibility,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WorktreeRow {
    pub worktree: WorktreeEntry,
    pub state: RowState,
    count_freshness: CountFreshness,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RowState {
    Checking,
    Known(WorktreeState),
    BeingRemoved,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RowAction {
    Show(PaneId),
    Remove,
    Forget,
    CheckAgain,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RowText {
    pub note: String,
    pub action: Option<RowAction>,
}

impl RowAction {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Show(_) => "Show it",
            Self::Remove => "Remove",
            Self::Forget => "Forget",
            Self::CheckAgain => "Check again",
        }
    }
}

impl WorktreeList {
    pub fn of(place: RepositoryPlace, worktrees: Vec<WorktreeEntry>) -> Self {
        let rows = worktrees
            .into_iter()
            .filter(|worktree| !worktree.is_main)
            .map(|worktree| WorktreeRow {
                worktree,
                state: RowState::Checking,
                count_freshness: CountFreshness::AwaitingCheck,
            })
            .collect();
        Self {
            place,
            rows,
            visibility: ListVisibility::Shown,
        }
    }

    pub(super) fn set_state(&mut self, folder: &Path, state: RowState) {
        let row = self
            .rows
            .iter_mut()
            .find(|row| row.worktree.folder == folder);
        if let Some(row) = row {
            row.count_freshness = match state {
                RowState::Checking => CountFreshness::AwaitingCheck,
                _ => CountFreshness::Invalidated,
            };
            row.state = state;
        }
    }

    pub(super) fn forget(&mut self, folder: &Path) {
        self.rows.retain(|row| row.worktree.folder != folder);
    }
}

impl WorktreeRow {
    fn receive_check(&mut self, checked: &CheckedWorktree) {
        let is_unambiguous = self.worktree == checked.worktree
            && self.count_freshness == CountFreshness::AwaitingCheck;
        let is_checked = matches!(checked.state, WorktreeState::Checked(_));
        self.count_freshness = match is_unambiguous && is_checked {
            true => CountFreshness::CheckedAt(Instant::now()),
            false => CountFreshness::Invalidated,
        };
        self.state = RowState::Known(checked.state.clone());
    }

    pub fn text(&self, open_panes: &[PaneId]) -> RowText {
        if self.state == RowState::BeingRemoved {
            return waits("Removing\u{2026}");
        }
        if let Some(pane) = open_panes.first() {
            return RowText {
                note: "Open".into(),
                action: Some(RowAction::Show(*pane)),
            };
        }
        match &self.state {
            RowState::BeingRemoved => waits("Removing\u{2026}"),
            RowState::Checking => waits("Checking\u{2026}"),
            RowState::Known(state) => self.text_of_state(state),
        }
    }

    fn text_of_state(&self, state: &WorktreeState) -> RowText {
        match state {
            WorktreeState::Checked(contents) => RowText {
                note: summary_of(contents),
                action: Some(RowAction::Remove),
            },
            WorktreeState::FolderMissing => RowText {
                note: "Folder missing".into(),
                action: Some(RowAction::Forget),
            },
            WorktreeState::Locked if self.worktree.lock == Some(WorktreeLock::BeingMade) => {
                waits("Being created")
            }
            WorktreeState::Locked => waits("Locked by git. Unlock it in a shell first."),
            WorktreeState::Unknown => RowText {
                note: "Git didn't answer".into(),
                action: Some(RowAction::CheckAgain),
            },
        }
    }
}

fn waits(note: &str) -> RowText {
    RowText {
        note: note.into(),
        action: None,
    }
}

fn summary_of(contents: &WorktreeContents) -> String {
    let changed_files = contents.changed_files.len();
    if changed_files > 0 {
        return counted(changed_files, "changed file");
    }
    if contents.commits_on_no_branch > 0 {
        let commits = counted(contents.commits_on_no_branch, "commit");
        return format!("{commits} on no branch");
    }
    let main = &contents.main_name;
    if contents.commits_not_in_main > 0 {
        let commits = counted(contents.commits_not_in_main, "commit");
        return format!("Clean, {commits} not in {main}");
    }
    format!("Clean, everything in {main}")
}

impl Application {
    pub fn worktree_list(&self) -> Option<&WorktreeList> {
        self.worktrees
            .list
            .as_ref()
            .filter(|list| list.visibility == ListVisibility::Shown)
    }

    pub(crate) fn known_worktree_change_count(&self, pane: PaneId) -> Option<usize> {
        let pane = self.pane(pane)?;
        let place = pane.repository.as_ref()?;
        let list = self.worktrees.list.as_ref()?;
        let is_same_repository = place.main_folder == list.place.main_folder;
        if !is_same_repository || Whereabouts::of(pane).is_elsewhere() {
            return None;
        }
        place.worktree.as_ref()?;
        let mut rows = list
            .rows
            .iter()
            .filter(|row| row.worktree.folder == place.folder);
        let row = rows.next()?;
        let has_one_match = rows.next().is_none();
        let is_same_branch = row.worktree.branch == pane.branch;
        let is_current = has_one_match && is_same_branch && row.count_freshness.is_current();
        match &row.state {
            RowState::Known(WorktreeState::Checked(contents)) if is_current => {
                Some(contents.changed_files.len())
            }
            _ => None,
        }
    }

    pub(in crate::application) fn invalidate_worktree_count(&mut self, pane: PaneId) {
        let Some(folder) = self.repository_of(pane).map(|place| place.folder.clone()) else {
            return;
        };
        let Some(list) = &mut self.worktrees.list else {
            return;
        };
        for row in list
            .rows
            .iter_mut()
            .filter(|row| row.worktree.folder == folder)
        {
            row.count_freshness = CountFreshness::Invalidated;
        }
    }

    pub fn want_worktree_list(&self, pane: PaneId) {
        if let Some(place) = self.repository_of(pane).cloned() {
            self.request(Request::Worktrees(WorktreeRequest::ReadList(place)));
        }
    }

    pub(super) fn show_worktree_list(&mut self, list: WorktreeList, cx: &mut Context<Self>) {
        if self.is_waiting_for_an_answer() {
            return;
        }
        self.worktrees.list = Some(list);
        cx.emit(ApplicationEvent::WorktreeListWanted);
        cx.notify();
    }

    pub fn close_worktree_list(&mut self, cx: &mut Context<Self>) {
        if let Some(list) = &mut self.worktrees.list {
            list.visibility = ListVisibility::Closed;
        }
        self.give_keyboard_back(cx);
        cx.notify();
    }

    pub(in crate::application) fn bring_worktree_list_back(&mut self, cx: &mut Context<Self>) {
        let is_question_open = self.question.is_some();
        let resting = self.worktrees.list.as_mut();
        let Some(list) = resting
            .filter(|list| !is_question_open && list.visibility == ListVisibility::Suspended)
        else {
            return;
        };
        list.visibility = ListVisibility::Shown;
        cx.emit(ApplicationEvent::WorktreeListWanted);
    }

    pub fn use_row_of_worktree(&mut self, folder: &Path, cx: &mut Context<Self>) {
        let Some(list) = self.worktree_list() else {
            return;
        };
        let place = list.place.clone();
        let mut rows = list.rows.iter();
        let Some(row) = rows.find(|row| row.worktree.folder == folder).cloned() else {
            return;
        };
        let Some(action) = row.text(&self.panes_in_working_copy(folder)).action else {
            return;
        };
        let target = RemovalTarget {
            main_folder: place.main_folder,
            worktree: row.worktree,
        };
        match action {
            RowAction::Show(pane) => self.leave_list_for_pane(pane, cx),
            RowAction::Remove | RowAction::Forget => self.check_before_removing(target),
            RowAction::CheckAgain => {
                self.set_row_of_worktree(folder, RowState::Checking);
                self.request_check(&target);
            }
        }
        cx.notify();
    }

    fn leave_list_for_pane(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        self.worktrees.list = None;
        cx.emit(ApplicationEvent::WorktreeDialogDone);
        self.focus_pane(pane, cx);
    }

    pub(super) fn set_row_of_worktree(&mut self, folder: &Path, state: RowState) {
        if let Some(list) = &mut self.worktrees.list {
            list.set_state(folder, state);
        }
    }

    pub(super) fn update_row_of_worktree(&mut self, checked: &CheckedWorktree) {
        let folder = &checked.worktree.folder;
        let is_being_removed = self
            .worktrees
            .being_removed
            .iter()
            .any(|target| target.worktree.folder == *folder);
        if is_being_removed {
            return;
        }
        let Some(list) = &mut self.worktrees.list else {
            return;
        };
        let row = list
            .rows
            .iter_mut()
            .find(|row| row.worktree.folder == *folder);
        if let Some(row) = row {
            row.receive_check(checked);
        }
    }
}
