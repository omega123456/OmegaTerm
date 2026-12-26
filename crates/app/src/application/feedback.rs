use std::time::Duration;

use gpui::{Context, Task};
use omegaterm_engine::contract::layout::Layout;
use omegaterm_engine::contract::stored_layouts::NamedLayout;
use omegaterm_engine::workspace::loading::AddedParts;
use omegaterm_engine::workspace::reopening::ClosedPart;

use crate::window::staying::{ReasonsToStay, TouchOfMessage};

use super::opening_agents::OpenedAgentsNote;
use super::state::Application;

const TIME_FOR_A_NOTE: Duration = Duration::from_millis(1800);
const TIME_FOR_A_LONG_NOTE: Duration = Duration::from_secs(6);
const LONGEST_SHORT_NOTE: usize = 48;
const TIME_FOR_A_BUTTON: Duration = Duration::from_secs(7);

#[derive(Clone, Debug, PartialEq)]
pub enum Feedback {
    Note(String),
    Reopen(ClosedPart),
    Undo(UndoneChange),
    OpenedAgents(OpenedAgentsNote),
    AgentsPutAway(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct UndoneChange {
    pub text: String,
    pub step: UndoStep,
}

#[derive(Clone, Debug, PartialEq)]
pub enum UndoStep {
    GoBack(Layout),
    PutLayoutBack(NamedLayout),
    RemoveAddedTabs(AddedParts),
}

pub struct ShownFeedback {
    pub feedback: Feedback,
    reasons_to_stay: ReasonsToStay,
    _hiding: Option<Task<()>>,
}

impl Feedback {
    pub fn text(&self) -> String {
        match self {
            Self::Note(text) => text.clone(),
            Self::Reopen(closed) => closed.message().into(),
            Self::Undo(undone) => undone.text.clone(),
            Self::OpenedAgents(opened) => opened.text.clone(),
            Self::AgentsPutAway(text) => text.clone(),
        }
    }

    fn time_shown(&self) -> Duration {
        match self {
            Self::Note(text) if text.chars().count() > LONGEST_SHORT_NOTE => TIME_FOR_A_LONG_NOTE,
            Self::Note(_) => TIME_FOR_A_NOTE,
            Self::Reopen(_) | Self::Undo(_) | Self::OpenedAgents(_) | Self::AgentsPutAway(_) => {
                TIME_FOR_A_BUTTON
            }
        }
    }
}

impl ShownFeedback {
    fn new(feedback: Feedback, reasons_to_stay: ReasonsToStay, cx: &Context<Application>) -> Self {
        let hiding = (!reasons_to_stay.must_stay()).then(|| hide_after(feedback.time_shown(), cx));
        Self {
            feedback,
            reasons_to_stay,
            _hiding: hiding,
        }
    }
}

impl Application {
    pub fn feedback(&self) -> Option<&Feedback> {
        self.feedback.as_ref().map(|shown| &shown.feedback)
    }

    pub fn show_note(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.show_feedback(Feedback::Note(text.into()), cx);
    }

    pub(super) fn show_feedback(&mut self, feedback: Feedback, cx: &mut Context<Self>) {
        let reasons_to_stay = self
            .feedback
            .as_ref()
            .map(|shown| shown.reasons_to_stay)
            .unwrap_or_default();
        self.feedback = Some(ShownFeedback::new(feedback, reasons_to_stay, cx));
        cx.notify();
    }

    pub fn note_touched_feedback(&mut self, touch: TouchOfMessage, cx: &Context<Self>) {
        let Some(shown) = self.feedback.take() else {
            return;
        };
        let reasons_to_stay = shown.reasons_to_stay.after(touch);
        self.feedback = Some(ShownFeedback::new(shown.feedback, reasons_to_stay, cx));
    }

    pub(super) fn hide_feedback(&mut self, cx: &mut Context<Self>) {
        self.feedback = None;
        cx.notify();
    }
}

fn hide_after(time_shown: Duration, cx: &Context<Application>) -> Task<()> {
    let time_is_up = cx.background_executor().timer(time_shown);
    cx.spawn(async move |application, cx| {
        time_is_up.await;
        let _ = application.update(cx, Application::hide_feedback);
    })
}
