use std::time::Instant;

use gpui::{
    AnyElement, InteractiveElement as _, IntoElement as _, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div,
};
use gpui_component::tooltip::Tooltip;
use omegaterm_engine::contract::agents::AgentStatus;

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::pane_state::PaneState;
use crate::window::controls::SMALL_TEXT_SIZE;
use crate::window::elapsed::elapsed_text;

const NO_COMMAND_LINE: &str = "No command line";
const NO_COMMAND_LINE_EXPLAINED: &str =
    "Typing goes straight to the shell here. Suggestions and history come from that shell.";
const LABEL_CORNER: f32 = 4.0;
const LABEL_PADDING: f32 = 6.0;

pub fn pane_note(pane: &PaneState, colours: &WindowColours) -> Option<AnyElement> {
    if let Some(text) = running_text(pane) {
        return Some(quiet_text(text, colours));
    }
    pane.has_no_command_line().then(|| {
        small_label(NO_COMMAND_LINE, colours)
            .id("no-command-line")
            .tooltip(|window, cx| Tooltip::new(NO_COMMAND_LINE_EXPLAINED).build(window, cx))
            .into_any_element()
    })
}

pub fn running_text(pane: &PaneState) -> Option<String> {
    let is_running_command = pane.agent.is_none() && pane.status() == AgentStatus::Working;
    let since = pane.status_since().filter(|_| is_running_command)?;
    let elapsed = elapsed_text(Instant::now().saturating_duration_since(since));
    let percentage = pane
        .percentage()
        .map(|percentage| format!("{}% · ", percentage.value()))
        .unwrap_or_default();
    Some(format!("Running · {percentage}{elapsed}"))
}

pub fn small_label(text: impl Into<SharedString>, colours: &WindowColours) -> gpui::Div {
    div()
        .flex_none()
        .px(sized(LABEL_PADDING))
        .rounded(sized(LABEL_CORNER))
        .bg(colours.raised)
        .text_size(sized(SMALL_TEXT_SIZE))
        .child(text.into())
}

fn quiet_text(text: String, colours: &WindowColours) -> AnyElement {
    div()
        .flex_none()
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colours.quiet)
        .child(text)
        .into_any_element()
}
