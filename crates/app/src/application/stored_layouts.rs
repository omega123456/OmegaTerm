use gpui::Context;
use omegaterm_engine::contract::layout::Layout;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::stored_layouts::{
    LayoutsRequest, NamedLayout, SavedLayout, Snapshot, Snapshots, SnapshotsRequest, StoredLayoutId,
};

use super::feedback::{Feedback, UndoStep, UndoneChange};
use super::questions::{AnswerLabels, Question, QuestionKind};
use super::state::Application;

const SNAPSHOT_TAKEN_NOTE: &str = "Snapshot taken";
const CHANGES_SAVED_TEXT: &str = "Changes saved";
const DELETING_NOTE: &str = "This layout is removed for good. Your open tabs stay as they are.";
const DELETE_ANSWERS: AnswerLabels = AnswerLabels {
    cancel: "Cancel",
    other: None,
    confirm: "Delete",
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StoredLayouts {
    pub(super) layouts: Vec<SavedLayout>,
    pub(super) snapshots: Snapshots,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LayoutUse {
    NotInUse,
    InUse,
    InUseAndChanged,
}

pub struct NewLayoutName {
    pub id: StoredLayoutId,
    pub name: String,
}

impl StoredLayouts {
    pub fn layouts(&self) -> &[SavedLayout] {
        &self.layouts
    }

    pub const fn snapshots(&self) -> &Snapshots {
        &self.snapshots
    }

    pub fn layout(&self, id: &StoredLayoutId) -> Option<&SavedLayout> {
        self.layouts.iter().find(|layout| layout.id == *id)
    }

    pub fn layout_called(&self, name: &str) -> Option<&SavedLayout> {
        let wanted = name.trim().to_lowercase();
        self.layouts
            .iter()
            .find(|layout| layout.name.to_lowercase() == wanted)
    }

    pub fn snapshot(&self, id: &StoredLayoutId) -> Option<&Snapshot> {
        self.snapshots
            .manual
            .iter()
            .chain(&self.snapshots.daily)
            .find(|snapshot| snapshot.id == *id)
    }
}

impl Application {
    pub const fn stored_layouts(&self) -> &StoredLayouts {
        &self.stored_layouts
    }

    pub fn is_same_as_now(&self, layout: &Layout) -> bool {
        layout.has_same_content_as(self.workspace.layout())
    }

    pub fn use_of_layout(&self, layout: &SavedLayout) -> LayoutUse {
        let current = self.workspace.layout();
        if current.loaded_from.as_ref() != Some(&layout.id) {
            return LayoutUse::NotInUse;
        }
        if layout.layout.has_same_arrangement_as(current) {
            return LayoutUse::InUse;
        }
        LayoutUse::InUseAndChanged
    }

    pub(super) fn use_saved_layouts(&mut self, layouts: Vec<SavedLayout>, cx: &mut Context<Self>) {
        self.stored_layouts.layouts = layouts;
        cx.notify();
    }

    pub(super) fn use_snapshots(&mut self, snapshots: Snapshots, cx: &mut Context<Self>) {
        self.stored_layouts.snapshots = snapshots;
        cx.notify();
    }

    pub(super) fn change_layouts(&self, request: LayoutsRequest) {
        self.request(Request::Layouts(request));
    }

    pub(super) fn change_snapshots(&self, request: SnapshotsRequest) {
        self.request(Request::Snapshots(request));
    }

    pub fn take_snapshot(&mut self, cx: &mut Context<Self>) {
        let layout = self.workspace.layout().clone();
        self.change_snapshots(SnapshotsRequest::Take(layout));
        self.show_note(SNAPSHOT_TAKEN_NOTE, cx);
    }

    pub fn save_changes_to_layout(&mut self, id: &StoredLayoutId, cx: &mut Context<Self>) {
        let Some(saved) = self.stored_layouts.layout(id).cloned() else {
            return;
        };
        let earlier = NamedLayout {
            id: saved.id.clone(),
            name: saved.name.clone(),
            layout: saved.layout,
        };
        self.change_layouts(LayoutsRequest::Save(NamedLayout {
            id: saved.id,
            name: saved.name,
            layout: self.workspace.layout().clone(),
        }));
        let undone = UndoneChange {
            text: CHANGES_SAVED_TEXT.into(),
            step: UndoStep::PutLayoutBack(earlier),
        };
        self.show_feedback(Feedback::Undo(undone), cx);
    }

    pub fn rename_layout(&mut self, new_name: NewLayoutName, cx: &mut Context<Self>) {
        let NewLayoutName { id, name } = new_name;
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let other = self
            .stored_layouts
            .layout_called(name)
            .filter(|layout| layout.id != id);
        if let Some(other) = other {
            self.show_note(name_taken_note(&other.name), cx);
            return;
        }
        self.change_layouts(LayoutsRequest::Rename {
            id,
            name: name.into(),
        });
    }

    pub fn delete_layout_when_agreed(&mut self, id: &StoredLayoutId, cx: &mut Context<Self>) {
        let Some(layout) = self.stored_layouts.layout(id) else {
            return;
        };
        let title = format!("Delete \"{}\"?", layout.name);
        let kind = QuestionKind::DeleteLayout(id.clone());
        self.ask(
            Question {
                notes: vec![DELETING_NOTE.into()],
                ..Question::new(kind, title, DELETE_ANSWERS)
            },
            cx,
        );
    }

    pub(super) fn delete_layout(&mut self, id: StoredLayoutId, cx: &mut Context<Self>) {
        if self.workspace.layout().loaded_from.as_ref() == Some(&id) {
            self.change_workspace(self.workspace.with_loaded_from(None), cx);
        }
        self.change_layouts(LayoutsRequest::Delete(id));
    }
}

pub fn name_taken_note(name: &str) -> String {
    format!("There is already a layout called \"{name}\".")
}
