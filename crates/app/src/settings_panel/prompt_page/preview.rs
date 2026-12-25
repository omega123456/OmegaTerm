use std::ops::Range;

use gpui::{
    HighlightStyle, InteractiveElement as _, IntoElement, ParentElement as _, Role,
    StatefulInteractiveElement as _, Styled as _, StyledText, div, relative,
};
use omegaterm_engine::command_line::prompt::{PromptWord, WrittenPrompt};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::ColourPalette;
use omegaterm_engine::contract::prompt::PromptLines;

use crate::app_zoom::sized;
use crate::application::state::Application;
use crate::terminal_pane::cell_colours::role_colour;

const MOST_LINES: f32 = 3.0;
const TEXT_SIZE: f32 = 12.0;
const LINE_HEIGHT: f32 = 1.5;
const PADDING: f32 = 8.0;
const BORDERS: f32 = 2.0;
const HEIGHT: f32 = MOST_LINES * TEXT_SIZE * LINE_HEIGHT + PADDING + PADDING + BORDERS;
const CORNER: f32 = 6.0;
const UNBREAKABLE_SPACE: &str = "\u{a0}";

#[derive(Default)]
struct ColouredText {
    text: String,
    colours: Vec<(Range<usize>, HighlightStyle)>,
}

impl ColouredText {
    fn of(prompt: &WrittenPrompt, palette: &ColourPalette) -> Self {
        let mut coloured = Self::default();
        for word in &prompt.line {
            coloured.add(word, palette);
        }
        if !prompt.line.is_empty() {
            coloured.text.push_str(after_line(prompt.lines));
        }
        if let Some(symbol) = &prompt.symbol {
            coloured.add(symbol, palette);
        }
        coloured
    }

    fn add(&mut self, word: &PromptWord, palette: &ColourPalette) {
        let start = self.text.len();
        self.text.push_str(&kept_together(&word.text));
        let style = HighlightStyle {
            color: Some(role_colour(palette, word.role)),
            ..HighlightStyle::default()
        };
        self.colours.push((start..self.text.len(), style));
    }
}

fn kept_together(word: &str) -> String {
    let is_gap = word.trim().is_empty();
    match is_gap {
        true => word.into(),
        false => word.replace(' ', UNBREAKABLE_SPACE),
    }
}

const fn after_line(lines: PromptLines) -> &'static str {
    match lines {
        PromptLines::Two => "\n",
        PromptLines::One => " ",
    }
}

pub(super) fn preview(application: &Application) -> impl IntoElement {
    let palette = application.appearance().palette();
    let settings = application.settings();
    let prompt = WrittenPrompt::sample(&settings.prompt);
    let ColouredText { text, colours } = ColouredText::of(&prompt, palette);
    let spoken = format!("Preview: {}", text.replace(['\n', '\u{a0}'], " "));
    div()
        .id("prompt-preview")
        .debug_selector(|| "prompt-preview".into())
        .role(Role::Image)
        .aria_label(spoken)
        .h(sized(HEIGHT))
        .overflow_hidden()
        .p(sized(PADDING))
        .rounded(sized(CORNER))
        .border_1()
        .border_color(application.appearance().colours().line)
        .bg(role_colour(palette, ColourRole::Background))
        .text_color(role_colour(palette, ColourRole::Foreground))
        .font_family(settings.look.font_family.clone())
        .text_size(sized(TEXT_SIZE))
        .line_height(relative(LINE_HEIGHT))
        .child(StyledText::new(text).with_highlights(colours))
}
