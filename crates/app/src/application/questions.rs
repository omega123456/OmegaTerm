use std::time::Instant;

use omegaterm_engine::contract::agents::{AgentDescription, AgentStatus};
use omegaterm_engine::contract::identifiers::{PaneId, TabId};
use omegaterm_engine::contract::input::PasteStyle;
use omegaterm_engine::contract::settings::{SettingChange, SettingsRequest};
use omegaterm_engine::workspace::closing::{ClosingQuestion, PaneWork, WorkKind};
use std::sync::Arc;

use gpui::Context;

use omegaterm_engine::contract::stored_layouts::StoredLayoutId;
use omegaterm_engine::contract::worktrees::ChangedFile;
use omegaterm_engine::workspace::loading::AddedParts;

use crate::background_agents::offers::AgentIds;

use super::bringing_layouts::WantedLayout;
use super::events::ApplicationEvent;
use super::state::Application;
use super::worktrees::clean_up_question::CleanWorktrees;
use super::worktrees::removing::{AgreedRemoval, RemovalTarget};

const LAYOUT_NOTE: &str =
    "Your tabs, groups and splits come back. What was running stops and doesn't restart.";
const LAYOUT_NOTE_WITH_AGENTS: &str = "Your tabs, groups and splits come back. Agents continue their conversations. Other commands don't restart.";
const PASTE_NOTE: &str = "The program gets each line as if you had typed it and pressed Enter.";
const STOP_ASKING_LABEL: &str = "Don't ask again for commands. Agents always ask.";
const PREVIEW_LENGTH: usize = 60;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClosingTarget {
    Pane(PaneId),
    Tab(TabId),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PastedLines {
    pub pane: PaneId,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum QuestionKind {
    Close(ClosingTarget),
    Quit,
    Restart,
    Paste(PastedLines),
    BringLayout(WantedLayout),
    DeleteLayout(StoredLayoutId),
    RemoveAddedTabs(AddedParts),
    RemoveWorktree(AgreedRemoval),
    RemoveCleanWorktrees(CleanWorktrees),
    CheckWorktreeAgain(RemovalTarget),
    OpenAgents(AgentIds),
}

#[derive(Clone, Debug, PartialEq)]
pub struct StoppedProgram {
    pub name: String,
    pub place: String,
    pub agent: Option<Arc<AgentDescription>>,
    pub status: AgentStatus,
    pub since: Option<Instant>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub kind: QuestionKind,
    pub title: String,
    pub changed_files: Vec<ChangedFile>,
    pub notes: Vec<String>,
    pub preview: Option<String>,
    pub stopped: Vec<StoppedProgram>,
    pub answers: AnswerLabels,
    pub choice: Option<QuestionChoice>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AnswerLabels {
    pub cancel: &'static str,
    pub other: Option<&'static str>,
    pub confirm: &'static str,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Answer {
    Cancel,
    Other,
    Confirm { is_choice_ticked: bool },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum QuestionChoice {
    StopAsking,
    DeleteBranch(String),
    DeleteBranches,
}

impl QuestionChoice {
    pub fn label(&self) -> String {
        match self {
            Self::StopAsking => STOP_ASKING_LABEL.into(),
            Self::DeleteBranch(branch) => format!("Also delete the branch {branch}"),
            Self::DeleteBranches => "Also delete their branches".into(),
        }
    }
}

pub(super) const CLOSE_ANSWERS: AnswerLabels = AnswerLabels {
    cancel: "Keep open",
    other: None,
    confirm: "Close and stop",
};
const QUIT_ANSWERS: AnswerLabels = AnswerLabels {
    cancel: "Cancel",
    other: None,
    confirm: "Quit and stop",
};
const RESTART_ANSWERS: AnswerLabels = AnswerLabels {
    cancel: "Keep working",
    other: None,
    confirm: "Restart and stop",
};
const PASTE_ANSWERS: AnswerLabels = AnswerLabels {
    cancel: "Cancel",
    other: Some("Paste as one line"),
    confirm: "Paste",
};

impl Application {
    pub const fn question(&self) -> Option<&Question> {
        self.question.as_ref()
    }

    pub fn is_waiting_for_an_answer(&self) -> bool {
        self.question.is_some() || self.layout_to_name.is_some() || self.worktrees.has_dialog()
    }

    pub fn close_when_agreed(&mut self, target: ClosingTarget, cx: &mut Context<Self>) {
        let panes = self.panes_of(target);
        let Some(closing) = self.question_before_stopping(&panes) else {
            self.close_now(target, cx);
            return;
        };
        let name = self.name_of(target);
        let title = format!("Close \"{name}\" and stop {}?", closing.summary());
        self.ask(
            Question {
                notes: self.note_about_worktrees(&panes),
                choice: closing
                    .can_be_switched_off()
                    .then_some(QuestionChoice::StopAsking),
                stopped: self.stopped_programs(&closing),
                ..Question::new(QuestionKind::Close(target), title, CLOSE_ANSWERS)
            },
            cx,
        );
    }

    pub fn quit_when_agreed(&mut self, cx: &mut Context<Self>) {
        if self.is_leaving() {
            return;
        }
        let Some(closing) = self.question_before_stopping(&self.workspace.all_panes()) else {
            self.quit_now(cx);
            return;
        };
        let title = format!("Quit omegaTerm and stop {}?", closing.summary());
        self.ask(
            Question {
                notes: vec![self.layout_note().into()],
                stopped: self.stopped_programs(&closing),
                ..Question::new(QuestionKind::Quit, title, QUIT_ANSWERS)
            },
            cx,
        );
    }

    pub fn restart_when_agreed(&mut self, cx: &mut Context<Self>) {
        if self.is_leaving() {
            return;
        }
        let Some(closing) = self.question_before_stopping(&self.workspace.all_panes()) else {
            self.restart_now(cx);
            return;
        };
        let title = format!("Restart and stop {}?", closing.summary());
        self.ask(
            Question {
                notes: vec![self.layout_note().into()],
                stopped: self.stopped_programs(&closing),
                ..Question::new(QuestionKind::Restart, title, RESTART_ANSWERS)
            },
            cx,
        );
    }

    fn layout_note(&self) -> &'static str {
        if self.settings.general.resume_agents {
            return LAYOUT_NOTE_WITH_AGENTS;
        }
        LAYOUT_NOTE
    }

    pub fn ask_before_pasting(&mut self, pasted: PastedLines, cx: &mut Context<Self>) {
        let Some(pane) = self.panes.get(&pasted.pane) else {
            return;
        };
        let lines = pasted.text.lines().count();
        let program = pane.title();
        let title = format!("Paste {lines} lines into {program}?");
        let first_line = pasted.text.lines().next().unwrap_or_default();
        let preview = first_line.chars().take(PREVIEW_LENGTH).collect();
        self.ask(
            Question {
                notes: vec![PASTE_NOTE.into()],
                preview: Some(preview),
                ..Question::new(QuestionKind::Paste(pasted), title, PASTE_ANSWERS)
            },
            cx,
        );
    }

    pub fn answer(&mut self, answer: Answer, cx: &mut Context<Self>) {
        let Some(question) = self.question.take() else {
            return;
        };
        match answer {
            Answer::Cancel => {}
            Answer::Other => self.carry_out_other(question.kind, cx),
            Answer::Confirm { is_choice_ticked } => {
                let choice = question.choice.filter(|_| is_choice_ticked);
                self.carry_out(self.kind_with_choice(question.kind, choice), cx);
            }
        }
        cx.emit(ApplicationEvent::QuestionAnswered);
        self.give_keyboard_back(cx);
        self.bring_worktree_list_back(cx);
        cx.notify();
    }

    fn carry_out(&mut self, kind: QuestionKind, cx: &mut Context<Self>) {
        match kind {
            QuestionKind::Close(target) => self.close_now(target, cx),
            QuestionKind::Quit => self.quit_now(cx),
            QuestionKind::Restart => self.restart_now(cx),
            QuestionKind::Paste(pasted) => self.paste(pasted, PasteStyle::KeepLines),
            QuestionKind::BringLayout(wanted) => self.bring_layout(&wanted, cx),
            QuestionKind::DeleteLayout(id) => self.delete_layout(id, cx),
            QuestionKind::RemoveAddedTabs(added) => self.remove_added_tabs(&added, cx),
            QuestionKind::RemoveWorktree(agreed) => self.remove_worktree(agreed, cx),
            QuestionKind::RemoveCleanWorktrees(selection) => self.start_clean_up(selection, cx),
            QuestionKind::CheckWorktreeAgain(target) => self.check_before_removing(target),
            QuestionKind::OpenAgents(agents) => self.open_agents_in_tabs(&agents, cx),
        }
    }

    fn carry_out_other(&mut self, kind: QuestionKind, cx: &mut Context<Self>) {
        match kind {
            QuestionKind::Paste(pasted) => self.paste(pasted, PasteStyle::OneLine),
            QuestionKind::BringLayout(WantedLayout::Saved(id)) => self.add_tabs_of_layout(&id, cx),
            _ => {}
        }
    }

    fn kind_with_choice(&self, kind: QuestionKind, choice: Option<QuestionChoice>) -> QuestionKind {
        match (kind, choice) {
            (QuestionKind::RemoveWorktree(agreed), Some(QuestionChoice::DeleteBranch(_))) => {
                QuestionKind::RemoveWorktree(AgreedRemoval {
                    deletes_branch: true,
                    ..agreed
                })
            }
            (
                QuestionKind::RemoveCleanWorktrees(selection),
                Some(QuestionChoice::DeleteBranches),
            ) => QuestionKind::RemoveCleanWorktrees(selection.with_branch_deletion()),
            (kind, Some(QuestionChoice::StopAsking)) => {
                self.stop_asking();
                kind
            }
            (kind, _) => kind,
        }
    }

    fn stop_asking(&self) {
        self.change_settings(SettingsRequest::Change(SettingChange::AskBeforeStopping(
            false,
        )));
    }

    pub(super) fn ask(&mut self, question: Question, cx: &mut Context<Self>) {
        self.make_way_for_question(&question);
        self.question = Some(question);
        cx.emit(ApplicationEvent::QuestionAsked);
        cx.notify();
    }

    pub(super) fn question_before_stopping(&self, panes: &[PaneId]) -> Option<ClosingQuestion> {
        let work = panes
            .iter()
            .filter(|pane| !self.workspace.shows_background_agent(**pane))
            .filter_map(|pane| self.panes.get(pane).map(|state| state.work(*pane)));
        ClosingQuestion::before_closing(work.collect::<Vec<PaneWork<'_>>>(), &self.settings.general)
    }

    pub(super) fn stopped_programs(&self, closing: &ClosingQuestion) -> Vec<StoppedProgram> {
        closing
            .stopped
            .iter()
            .filter_map(|work| self.stopped_program(work.pane, work.kind))
            .collect()
    }

    fn stopped_program(&self, pane: PaneId, kind: WorkKind) -> Option<StoppedProgram> {
        let state = self.panes.get(&pane)?;
        let tab = self.workspace.tab_holding(pane)?;
        let agent = state.agent.as_ref().filter(|_| kind == WorkKind::Agent);
        Some(StoppedProgram {
            name: state.title(),
            place: format!("{} · {}", tab.name, self.short_folder_of(state)),
            agent: agent.map(|report| Arc::clone(&report.agent)),
            status: state.status(),
            since: agent
                .map(|report| report.status_since)
                .or_else(|| state.status_since()),
        })
    }

    fn panes_of(&self, target: ClosingTarget) -> Vec<PaneId> {
        match target {
            ClosingTarget::Pane(pane) => vec![pane],
            ClosingTarget::Tab(tab) => self
                .workspace
                .tab(tab)
                .map(|tab| tab.splits.pane_ids())
                .unwrap_or_default(),
        }
    }

    fn name_of(&self, target: ClosingTarget) -> String {
        match target {
            ClosingTarget::Pane(pane) => self.pane_title(pane),
            ClosingTarget::Tab(tab) => self
                .workspace
                .tab(tab)
                .map(|tab| tab.name.clone())
                .unwrap_or_default(),
        }
    }
}

impl Question {
    pub(super) const fn new(kind: QuestionKind, title: String, answers: AnswerLabels) -> Self {
        Self {
            kind,
            title,
            changed_files: Vec::new(),
            notes: Vec::new(),
            preview: None,
            stopped: Vec::new(),
            answers,
            choice: None,
        }
    }

    pub const fn stops_programs(&self) -> bool {
        !self.stopped.is_empty()
    }

    pub const fn is_dangerous(&self) -> bool {
        let deletes_something = matches!(
            self.kind,
            QuestionKind::DeleteLayout(_)
                | QuestionKind::RemoveWorktree(_)
                | QuestionKind::RemoveCleanWorktrees(_)
        );
        self.stops_programs() || deletes_something
    }
}
