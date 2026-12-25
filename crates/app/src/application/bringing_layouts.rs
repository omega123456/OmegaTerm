use gpui::Context;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::layout::Layout;
use omegaterm_engine::contract::stored_layouts::{
    LayoutsRequest, Replacement, SnapshotsRequest, StoredLayoutId, WayBack,
};
use omegaterm_engine::workspace::loading::AddedParts;

use super::feedback::{Feedback, UndoStep, UndoneChange};
use super::questions::{AnswerLabels, CLOSE_ANSWERS, Question, QuestionKind};
use super::state::Application;
use super::stored_layouts::LayoutUse;

const LOADING_NOTE: &str =
    "What is running stops and doesn't restart. To keep it running, add the tabs instead.";
const REPLACING_NOTE: &str =
    "What is running stops and doesn't restart. The layout you have now stays in Snapshots.";
const GOING_BACK_NOTE: &str = "What is running stops and doesn't restart.";
const BACK_TEXT: &str = "Your layout is back";

const LOAD_ANSWERS: AnswerLabels = AnswerLabels {
    cancel: "Cancel",
    other: Some("Add tabs"),
    confirm: "Load and stop",
};
const RELOAD_ANSWERS: AnswerLabels = AnswerLabels {
    cancel: "Cancel",
    other: None,
    confirm: "Reload and stop",
};
const RESTORE_ANSWERS: AnswerLabels = AnswerLabels {
    cancel: "Cancel",
    other: None,
    confirm: "Restore and stop",
};
const GO_BACK_ANSWERS: AnswerLabels = AnswerLabels {
    cancel: "Cancel",
    other: None,
    confirm: "Go back and stop",
};

#[derive(Clone, Debug, PartialEq)]
pub enum WantedLayout {
    Saved(StoredLayoutId),
    Snapshot(StoredLayoutId),
    Earlier(Layout),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Manner {
    Load,
    Reload,
    Restore,
    GoBack,
}

struct Bringing {
    manner: Manner,
    name: String,
    layout: Layout,
}

impl Manner {
    const fn note(self) -> &'static str {
        match self {
            Self::Load => LOADING_NOTE,
            Self::Reload | Self::Restore => REPLACING_NOTE,
            Self::GoBack => GOING_BACK_NOTE,
        }
    }

    const fn answers(self) -> AnswerLabels {
        match self {
            Self::Load => LOAD_ANSWERS,
            Self::Reload => RELOAD_ANSWERS,
            Self::Restore => RESTORE_ANSWERS,
            Self::GoBack => GO_BACK_ANSWERS,
        }
    }
}

impl Bringing {
    fn question_title(&self, stopped: &str) -> String {
        let name = &self.name;
        match self.manner {
            Manner::Load => format!("Load \"{name}\" and stop {stopped}?"),
            Manner::Reload => format!("Reload \"{name}\" and stop {stopped}?"),
            Manner::Restore => format!("Restore \"{name}\" and stop {stopped}?"),
            Manner::GoBack => format!("Go back and stop {stopped}?"),
        }
    }

    fn done_text(&self) -> String {
        let name = &self.name;
        match self.manner {
            Manner::Load => format!("{name} loaded"),
            Manner::Reload => format!("{name} reloaded"),
            Manner::Restore => "Snapshot restored".into(),
            Manner::GoBack => BACK_TEXT.into(),
        }
    }

    fn replacement(&self) -> Option<Replacement> {
        match self.manner {
            Manner::Load => Some(Replacement::Loaded(self.name.clone())),
            Manner::Reload => Some(Replacement::Reloaded(self.name.clone())),
            Manner::Restore => Some(Replacement::Restored),
            Manner::GoBack => None,
        }
    }
}

impl Application {
    pub fn bring_layout_when_agreed(&mut self, wanted: WantedLayout, cx: &mut Context<Self>) {
        let Some(bringing) = self.bringing(&wanted) else {
            return;
        };
        let Some(closing) = self.question_before_stopping(&self.workspace.all_panes()) else {
            self.bring_layout(&wanted, cx);
            return;
        };
        let title = bringing.question_title(&closing.summary());
        let manner = bringing.manner;
        self.ask(
            Question {
                notes: vec![manner.note().into()],
                stopped: self.stopped_programs(&closing),
                ..Question::new(QuestionKind::BringLayout(wanted), title, manner.answers())
            },
            cx,
        );
    }

    pub(super) fn bring_layout(&mut self, wanted: &WantedLayout, cx: &mut Context<Self>) {
        let Some(bringing) = self.bringing(wanted) else {
            return;
        };
        let earlier = self.workspace.layout().clone();
        self.open_list = None;
        self.take_step_and_type(self.workspace.with_layout_loaded(&bringing.layout), cx);
        self.note_missing_folders(bringing.layout.missing_folders(), cx);
        if let WantedLayout::Saved(id) = wanted {
            self.change_layouts(LayoutsRequest::MarkUsed(id.clone()));
        }
        let text = bringing.done_text();
        let Some(replacement) = bringing.replacement() else {
            self.change_snapshots(SnapshotsRequest::ForgetWayBack);
            self.show_note(text, cx);
            return;
        };
        self.change_snapshots(SnapshotsRequest::KeepWayBack(WayBack {
            replacement,
            layout: earlier.clone(),
        }));
        let step = UndoStep::GoBack(earlier);
        self.show_feedback(Feedback::Undo(UndoneChange { text, step }), cx);
    }

    fn bringing(&self, wanted: &WantedLayout) -> Option<Bringing> {
        match wanted {
            WantedLayout::Saved(id) => self.bringing_saved(id),
            WantedLayout::Snapshot(id) => self.bringing_snapshot(id),
            WantedLayout::Earlier(layout) => Some(Bringing {
                manner: Manner::GoBack,
                name: String::new(),
                layout: layout.clone(),
            }),
        }
    }

    fn bringing_saved(&self, id: &StoredLayoutId) -> Option<Bringing> {
        let saved = self.stored_layouts.layout(id)?;
        let manner = match self.use_of_layout(saved) {
            LayoutUse::NotInUse => Manner::Load,
            LayoutUse::InUse | LayoutUse::InUseAndChanged => Manner::Reload,
        };
        Some(Bringing {
            manner,
            name: saved.name.clone(),
            layout: Layout {
                loaded_from: Some(id.clone()),
                ..saved.layout.clone()
            },
        })
    }

    fn bringing_snapshot(&self, id: &StoredLayoutId) -> Option<Bringing> {
        let snapshot = self.stored_layouts.snapshot(id)?;
        Some(Bringing {
            manner: Manner::Restore,
            name: self.name_of_snapshot(snapshot),
            layout: snapshot.layout.clone(),
        })
    }

    pub fn add_tabs_of_layout(&mut self, id: &StoredLayoutId, cx: &mut Context<Self>) {
        let Some(saved) = self.stored_layouts.layout(id).cloned() else {
            return;
        };
        let earlier = self.workspace.clone();
        self.open_list = None;
        self.take_step_and_type(self.workspace.with_tabs_added(&saved.layout), cx);
        self.note_missing_folders(saved.layout.missing_folders(), cx);
        let added = self.workspace.parts_added_since(&earlier);
        let undone = UndoneChange {
            text: format!("{} added", tabs_text(added.tabs.len())),
            step: UndoStep::RemoveAddedTabs(added),
        };
        self.show_feedback(Feedback::Undo(undone), cx);
    }

    fn remove_added_tabs_when_agreed(&mut self, added: AddedParts, cx: &mut Context<Self>) {
        let panes: Vec<PaneId> = added
            .tabs
            .iter()
            .filter_map(|tab| self.workspace.tab(*tab))
            .flat_map(|tab| tab.splits.pane_ids())
            .collect();
        let Some(closing) = self.question_before_stopping(&panes) else {
            self.remove_added_tabs(&added, cx);
            return;
        };
        let tabs = tabs_text(added.tabs.len());
        let title = format!("Close {tabs} and stop {}?", closing.summary());
        let kind = QuestionKind::RemoveAddedTabs(added);
        self.ask(
            Question {
                stopped: self.stopped_programs(&closing),
                ..Question::new(kind, title, CLOSE_ANSWERS)
            },
            cx,
        );
    }

    pub(super) fn remove_added_tabs(&mut self, added: &AddedParts, cx: &mut Context<Self>) {
        self.take_step_and_type(self.workspace.without_added(added), cx);
    }

    pub fn undo_layout_change(&mut self, cx: &mut Context<Self>) {
        let Some(Feedback::Undo(undone)) = self.feedback().cloned() else {
            return;
        };
        self.hide_feedback(cx);
        match undone.step {
            UndoStep::GoBack(earlier) => {
                self.bring_layout_when_agreed(WantedLayout::Earlier(earlier), cx);
            }
            UndoStep::RemoveAddedTabs(added) => self.remove_added_tabs_when_agreed(added, cx),
            UndoStep::PutLayoutBack(earlier) => {
                self.change_layouts(LayoutsRequest::Save(earlier));
            }
        }
    }
}

fn tabs_text(count: usize) -> String {
    match count {
        1 => "1 tab".into(),
        count => format!("{count} tabs"),
    }
}
