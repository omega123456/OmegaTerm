use std::time::Duration;

use gpui::{Context, Task};
use omegaterm_engine::workspace::reopening::ClosedPart;

use super::state::Application;

const TIME_FOR_A_NOTE: Duration = Duration::from_millis(1800);
const TIME_FOR_REOPENING: Duration = Duration::from_secs(7);

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Feedback {
    Note(String),
    Reopen(ClosedPart),
}

pub struct ShownFeedback {
    pub feedback: Feedback,
    _hiding: Task<()>,
}

impl Feedback {
    pub fn text(&self) -> String {
        match self {
            Self::Note(text) => text.clone(),
            Self::Reopen(closed) => closed.message().into(),
        }
    }

    pub const fn offers_reopening(&self) -> bool {
        matches!(self, Self::Reopen(_))
    }

    const fn time_shown(&self) -> Duration {
        match self {
            Self::Note(_) => TIME_FOR_A_NOTE,
            Self::Reopen(_) => TIME_FOR_REOPENING,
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
        let time_shown = cx.background_executor().timer(feedback.time_shown());
        let hiding = cx.spawn(async move |application, cx| {
            time_shown.await;
            let _ = application.update(cx, Self::hide_feedback);
        });
        self.feedback = Some(ShownFeedback {
            feedback,
            _hiding: hiding,
        });
        cx.notify();
    }

    pub(super) fn hide_feedback(&mut self, cx: &mut Context<Self>) {
        self.feedback = None;
        cx.notify();
    }
}
