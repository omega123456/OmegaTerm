use unicode_width::UnicodeWidthStr as _;

use super::user::UserKind;
use super::{PromptFacts, PromptLook};
use crate::contract::colour_roles::ColourRole;
use crate::contract::prompt::PromptLines;
use crate::terminal::colour_marks::{ROLE_OF_PROMPT_SYMBOL, ROLE_OF_PROMPT_SYMBOL_AFTER_FAILURE};
use crate::terminal::styled_text::StyledText;

const GAP: &str = " ";
const LINE_BREAK: &str = "\n";
const SYMBOL_OF_ADMINISTRATOR: &str = "#";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PromptWord {
    pub text: String,
    pub role: ColourRole,
}

impl PromptWord {
    pub(super) fn gap() -> Self {
        Self {
            text: GAP.into(),
            role: ColourRole::Foreground,
        }
    }
}

pub(super) fn width_of(words: &[PromptWord]) -> usize {
    words.iter().map(|word| word.text.width()).sum()
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WrittenPrompt {
    pub starts_with_empty_line: bool,
    pub line: Vec<PromptWord>,
    pub symbol: Option<PromptWord>,
    pub lines: PromptLines,
}

impl WrittenPrompt {
    pub(super) fn text(&self) -> String {
        let mut text = StyledText::default();
        if self.starts_with_empty_line {
            text.add_coloured(LINE_BREAK, ColourRole::Foreground);
        }
        for word in &self.line {
            text.add_coloured(&word.text, word.role);
        }
        if !self.line.is_empty() {
            text.add_coloured(self.after_line(), ColourRole::Foreground);
        }
        if let Some(symbol) = &self.symbol {
            text.add_coloured(&symbol.text, symbol.role);
            text.add_coloured(GAP, ColourRole::Foreground);
        }
        text.finish()
    }

    const fn after_line(&self) -> &'static str {
        match self.lines {
            PromptLines::Two => LINE_BREAK,
            PromptLines::One => GAP,
        }
    }
}

impl PromptFacts {
    pub fn written(&self, look: &PromptLook<'_>) -> WrittenPrompt {
        WrittenPrompt {
            starts_with_empty_line: look.settings.empty_line && self.has_something_above,
            line: self.fitting_line(look),
            symbol: self.symbol(look),
            lines: look.settings.lines,
        }
    }

    fn symbol(&self, look: &PromptLook<'_>) -> Option<PromptWord> {
        let text = match self.user.kind {
            UserKind::Administrator => SYMBOL_OF_ADMINISTRATOR,
            UserKind::Own | UserKind::Other => look.settings.symbol.as_str(),
        };
        let role = match self.has_failed() {
            true => ROLE_OF_PROMPT_SYMBOL_AFTER_FAILURE,
            false => ROLE_OF_PROMPT_SYMBOL,
        };
        (!text.is_empty()).then(|| PromptWord {
            text: text.into(),
            role,
        })
    }
}
