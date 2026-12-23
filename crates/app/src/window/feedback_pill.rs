use gpui::{
    AnyElement, Entity, FontWeight, InteractiveElement as _, IntoElement as _, ParentElement as _,
    Role, StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _,
};

use crate::app_zoom::sized;
use crate::application::state::Application;

use super::controls::FocusOutline as _;

const BOTTOM: f32 = 16.0;
const SIDE_PADDING: f32 = 16.0;
const PADDING: f32 = 6.0;
const GAP: f32 = 12.0;
const BUTTON_SIDE_PADDING: f32 = 10.0;
const BUTTON_PADDING: f32 = 2.0;

pub fn feedback_pill(application: &Entity<Application>, cx: &gpui::App) -> Option<AnyElement> {
    let state = application.read(cx);
    let feedback = state.feedback()?;
    let colours = *state.appearance().colours();
    let text = feedback.text();
    let button = feedback.offers_reopening().then(|| {
        let application = application.clone();
        div()
            .id("reopen")
            .debug_selector(|| "reopen".into())
            .focusable()
            .tab_stop(true)
            .role(Role::Button)
            .aria_label("Reopen")
            .px(sized(BUTTON_SIDE_PADDING))
            .py(sized(BUTTON_PADDING))
            .rounded_full()
            .bg(colours.pill_button)
            .focus_outline(&colours)
            .on_click(move |_, _, cx| application.update(cx, Application::reopen_closed))
            .child("Reopen")
    });
    let pill = div()
        .id("feedback")
        .role(Role::Status)
        .aria_label(text.clone())
        .flex()
        .items_center()
        .gap(sized(GAP))
        .px(sized(SIDE_PADDING))
        .py(sized(PADDING))
        .rounded_full()
        .bg(colours.ink)
        .text_color(colours.terminal)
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
