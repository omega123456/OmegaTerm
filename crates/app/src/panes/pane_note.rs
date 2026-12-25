use std::time::Instant;

use gpui::{
    AnyElement, FontWeight, InteractiveElement as _, IntoElement as _, ParentElement as _, Pixels,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
};
use gpui_component::tooltip::Tooltip;
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::elapsed::elapsed_text;

use crate::app_zoom::{drawn_length, sized};
use crate::appearance::WindowColours;
use crate::application::pane_state::PaneState;
use crate::window::controls::SMALL_TEXT_SIZE;
use crate::window::text_width::LetterLook;

const NO_COMMAND_LINE: &str = "No command line";
const NO_COMMAND_LINE_EXPLAINED: &str =
    "Typing goes straight to the shell here. Suggestions and history come from that shell.";
const LONGEST_USUAL_TIMES: [&str; 2] = ["#h ##m", "##m ##s"];
const LONGEST_USUAL_PERCENTAGE: &str = "##% · ";
const ANY_DIGIT: char = '#';
const DIGITS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
const LABEL_CORNER: f32 = 4.0;
const LABEL_PADDING: f32 = 6.0;

pub fn pane_note(pane: &PaneState, colours: &WindowColours) -> Option<AnyElement> {
    if let Some(text) = running_text(pane) {
        return Some(quiet_text(text, colours));
    }
    pane.has_no_command_line().then(|| {
        small_label(NO_COMMAND_LINE, colours)
            .id("no-command-line")
            .debug_selector(|| "no-command-line".into())
            .tooltip(|window, cx| Tooltip::new(NO_COMMAND_LINE_EXPLAINED).build(window, cx))
            .into_any_element()
    })
}

pub fn room_for_note(pane: &PaneState, window: &Window) -> Option<Pixels> {
    if let Some(text) = running_text(pane) {
        let shows_percentage = pane.percentage().is_some();
        return Some(room_for_running_text(&text, shows_percentage, window));
    }
    pane.has_no_command_line()
        .then(|| width_of_label(NO_COMMAND_LINE, window))
}

fn room_for_running_text(text: &str, shows_percentage: bool, window: &Window) -> Pixels {
    let percentage = match shows_percentage {
        true => LONGEST_USUAL_PERCENTAGE,
        false => "",
    };
    let letters = LetterLook::small(FontWeight::NORMAL);
    LONGEST_USUAL_TIMES
        .iter()
        .map(|time| text_while_running(percentage, time))
        .flat_map(|longest| DIGITS.map(|digit| longest.replace(ANY_DIGIT, digit)))
        .map(|longest| letters.width_of(&longest, window))
        .fold(letters.width_of(text, window), Pixels::max)
}

pub fn width_of_label(text: &str, window: &Window) -> Pixels {
    let padding = drawn_length(LABEL_PADDING, window) * 2.0;
    LetterLook::small(FontWeight::NORMAL).width_of(text, window) + padding
}

pub fn running_text(pane: &PaneState) -> Option<String> {
    let is_running_command = pane.agent.is_none() && pane.status() == AgentStatus::Working;
    let since = pane.status_since().filter(|_| is_running_command)?;
    let elapsed = elapsed_text(Instant::now().saturating_duration_since(since));
    let percentage = pane
        .percentage()
        .map(|percentage| format!("{}% · ", percentage.value()))
        .unwrap_or_default();
    Some(text_while_running(&percentage, &elapsed))
}

fn text_while_running(percentage: &str, elapsed: &str) -> String {
    format!("Running · {percentage}{elapsed}")
}

pub fn small_label(text: impl Into<SharedString>, colours: &WindowColours) -> gpui::Div {
    div()
        .flex_none()
        .px(sized(LABEL_PADDING))
        .rounded(sized(LABEL_CORNER))
        .bg(colours.label)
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
