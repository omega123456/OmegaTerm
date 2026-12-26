use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, FontWeight, HoverListenerMode,
    InteractiveElement as _, IntoElement as _, ParentElement as _, Role,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _,
};

use crate::app_zoom::sized;
use crate::application::feedback::Feedback;
use crate::application::state::Application;

use super::controls::pill_button;
use super::floating::FloatsOverWindow as _;
use super::staying::TouchOfMessage;

const BOTTOM: f32 = 16.0;
const SIDE_PADDING: f32 = 16.0;
const PADDING: f32 = 6.0;
const GAP: f32 = 12.0;

struct PillButton {
    id: &'static str,
    label: &'static str,
    action: fn(&mut Application, &mut Context<Application>),
}

impl PillButton {
    fn of(feedback: &Feedback) -> Option<Self> {
        match feedback {
            Feedback::Note(_) => None,
            Feedback::Reopen(_) => Some(Self {
                id: "reopen",
                label: "Reopen",
                action: Application::reopen_closed,
            }),
            Feedback::Undo(_) => Some(Self {
                id: "undo-layout-change",
                label: "Undo",
                action: Application::undo_layout_change,
            }),
            Feedback::OpenedAgents(opened) => Some(Self {
                id: "after-opening-agents",
                label: opened.button.label(),
                action: Application::press_button_after_opening_agents,
            }),
            Feedback::AgentsPutAway(_) => Some(Self {
                id: "show-agents-again",
                label: "Show again",
                action: Application::show_waiting_agents_again,
            }),
        }
    }
}

pub fn feedback_pill(
    application: &Entity<Application>,
    reopen_focus: &FocusHandle,
    cx: &App,
) -> Option<AnyElement> {
    let state = application.read(cx);
    let feedback = state.feedback()?;
    let colours = *state.appearance().colours();
    let text = feedback.text();
    let button = PillButton::of(feedback).map(|button| {
        let application = application.clone();
        pill_button(button.id, button.label, &colours)
            .track_focus(reopen_focus)
            .on_click(move |_, _, cx| application.update(cx, button.action))
    });
    let touched = application.clone();
    let pill = div()
        .id("feedback")
        .debug_selector(|| "feedback".into())
        .role(Role::Status)
        .aria_label(text.clone())
        .occlude()
        .hover_listener_mode(HoverListenerMode::InputModalityIndependent)
        .on_hover(move |is_pointed_at, _, cx| {
            let touch = TouchOfMessage::Pointer(*is_pointed_at);
            touched.update(cx, |application, cx| {
                application.note_touched_feedback(touch, cx);
            });
        })
        .flex()
        .items_center()
        .gap(sized(GAP))
        .px(sized(SIDE_PADDING))
        .py(sized(PADDING))
        .rounded_full()
        .floats_over_window(&colours)
        .font_weight(FontWeight::SEMIBOLD)
        .when(button.is_some(), |pill| pill.pr(sized(PADDING)))
        .child(text)
        .children(button);
    Some(
        div()
            .absolute()
            .bottom(sized(BOTTOM))
            .w_full()
            .flex()
            .justify_center()
            .child(pill)
            .into_any_element(),
    )
}
