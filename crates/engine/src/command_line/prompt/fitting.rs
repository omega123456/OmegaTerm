use super::parts::PartWriter;
use super::written::{PromptWord, width_of};
use super::{PromptFacts, PromptLook};
use crate::contract::prompt::{PromptLines, PromptPart};

const SHARE_OF_ONE_LINE: usize = 2;

const SAVINGS_IN_ORDER: [Saving; 6] = [
    Saving::ShorterFolder,
    Saving::Without(PromptPart::Clock),
    Saving::Without(PromptPart::Time),
    Saving::Without(PromptPart::Username),
    Saving::WithoutArrows,
    Saving::WithoutMark,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Saving {
    ShorterFolder,
    Without(PromptPart),
    WithoutArrows,
    WithoutMark,
}

impl PromptLook<'_> {
    const fn room(&self) -> usize {
        match self.settings.lines {
            PromptLines::Two => self.columns,
            PromptLines::One => self.columns / SHARE_OF_ONE_LINE,
        }
    }
}

impl PromptFacts {
    pub(super) fn fitting_line(&self, look: &PromptLook<'_>) -> Vec<PromptWord> {
        let line_with = |savings| {
            PartWriter {
                facts: self,
                settings: look.settings,
                savings,
            }
            .line()
        };
        let room = look.room();
        (0..SAVINGS_IN_ORDER.len())
            .map(|count| line_with(&SAVINGS_IN_ORDER[..count]))
            .find(|line| width_of(line) <= room)
            .unwrap_or_else(|| line_with(&SAVINGS_IN_ORDER))
    }
}
