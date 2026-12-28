use gpui::{
    AnyElement, Div, FontWeight, InteractiveElement as _, IntoElement as _, ParentElement as _,
    Styled as _, div, prelude::FluentBuilder as _,
};
use omegaterm_engine::contract::project_commands::{ProjectCommand, ToolAvailability};

use crate::app_zoom::sized;
use crate::application::pane_state::short_folder;
use crate::application::state::Application;
use crate::window::controls::SMALL_TEXT_SIZE;

use super::view::PaletteStyle;

const TEXT_SIZE: f32 = 14.0;
const SIDE_PADDING: f32 = 16.0;
const TOP_PADDING: f32 = 11.0;
const FACT_GAP: f32 = 12.0;
const ROW_GAP: f32 = 3.0;
const LABEL_WIDTH: f32 = 64.0;
const SURFACE_MIX: f32 = 0.6;

#[derive(Clone, Debug)]
pub(super) struct PreviewFact {
    pub label: &'static str,
    pub value: String,
}

#[derive(Clone, Debug)]
pub(super) struct CommandPreview {
    pub invocation: String,
    pub facts: Vec<PreviewFact>,
}

pub(super) fn preview_for(
    command: &ProjectCommand,
    application: &Application,
) -> Option<CommandPreview> {
    let invocation = command
        .insert_invocation
        .clone()
        .or_else(|| command.launch_invocation.clone())?;
    let mut facts = Vec::new();
    if let Some(before) = &command.before_hook {
        facts.push(PreviewFact {
            label: "Before",
            value: format!("{}: {}", before.name, before.body),
        });
    }
    if let Some(definition) = &command.definition {
        facts.push(PreviewFact {
            label: "Runs",
            value: definition.clone(),
        });
    }
    if let Some(after) = &command.after_hook {
        facts.push(PreviewFact {
            label: "After",
            value: format!("{}: {}", after.name, after.body),
        });
    }
    if !command.required_arguments.is_empty() {
        facts.push(PreviewFact {
            label: "Needs",
            value: command.required_arguments.join(", "),
        });
    }
    facts.push(PreviewFact {
        label: "In",
        value: short_folder(&command.working_folder, application.home()),
    });
    if let Some(launch) = &command.launch_invocation
        && launch != &invocation
    {
        facts.push(PreviewFact {
            label: "New pane",
            value: launch.clone(),
        });
    }
    if command.tool_availability == ToolAvailability::Missing {
        facts.push(PreviewFact {
            label: "Hint",
            value: format!(
                "{} was not found on this computer",
                command.source_kind.program()
            ),
        });
    }
    Some(CommandPreview { invocation, facts })
}

pub(super) fn preview_box(preview: &CommandPreview, style: &PaletteStyle) -> AnyElement {
    let colours = &style.colours;
    let background = colours.tab_bar.blend(colours.terminal.opacity(SURFACE_MIX));
    let (program, rest) = split_program_word(&preview.invocation);
    let command_line = div()
        .flex()
        .flex_wrap()
        .font_family(style.mono_font.clone())
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(sized(TEXT_SIZE))
        .child(div().text_color(style.command_colour).child(program))
        .when(!rest.is_empty(), |line| line.child(rest));
    div()
        .id("palette-preview")
        .flex()
        .flex_none()
        .flex_col()
        .gap(sized(ROW_GAP))
        .px(sized(SIDE_PADDING))
        .py(sized(TOP_PADDING))
        .border_t_1()
        .border_color(colours.line)
        .bg(background)
        .child(command_line)
        .children(
            preview
                .facts
                .iter()
                .map(|fact| preview_fact_row(fact, style)),
        )
        .into_any_element()
}

fn split_program_word(invocation: &str) -> (String, String) {
    match invocation.find(' ') {
        Some(space) => (
            invocation[..space].to_owned(),
            invocation[space..].to_owned(),
        ),
        None => (invocation.to_owned(), String::new()),
    }
}

fn preview_fact_row(fact: &PreviewFact, style: &PaletteStyle) -> Div {
    let colours = &style.colours;
    div()
        .flex()
        .items_start()
        .gap(sized(FACT_GAP))
        .text_size(sized(SMALL_TEXT_SIZE))
        .child(
            div()
                .flex_none()
                .w(sized(LABEL_WIDTH))
                .text_color(colours.quiet)
                .child(fact.label),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_family(style.mono_font.clone())
                .text_color(colours.ink)
                .child(fact.value.clone()),
        )
}
