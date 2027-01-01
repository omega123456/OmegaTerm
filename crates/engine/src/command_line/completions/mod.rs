pub mod files;
pub mod git;
pub mod menu;
pub mod posix_words;
pub mod remote_files;
pub mod typed_start;

use crate::contract::snapshot::Completion;

pub const MOST_COMPLETIONS: usize = 200;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct TypedText {
    pub text: String,
    pub cursor: usize,
}

impl TypedText {
    pub fn before_cursor(&self) -> String {
        self.text.chars().take(self.cursor).collect()
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FoundCompletions {
    pub start: usize,
    pub length: usize,
    pub items: Vec<Completion>,
}

pub fn plain_completion(text: impl Into<String>) -> Completion {
    Completion {
        text: text.into(),
        description: None,
    }
}
