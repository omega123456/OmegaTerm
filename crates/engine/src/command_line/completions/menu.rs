use super::{FoundCompletions, TypedText};
use crate::contract::snapshot::CompletionList;

const FOLDER_ENDINGS: [char; 2] = ['/', '\\'];

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OpenedMenu {
    Nothing,
    OnlyChoice(TypedText),
    Menu(CompletionMenu),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MenuMove {
    Next,
    Previous,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompletionMenu {
    typed: TypedText,
    found: FoundCompletions,
    shared_prefix: String,
    selected: Option<usize>,
}

impl CompletionMenu {
    pub fn open(typed: TypedText, found: FoundCompletions) -> OpenedMenu {
        let replacement = Replacement {
            typed: &typed,
            found: &found,
        };
        match found.items.as_slice() {
            [] => OpenedMenu::Nothing,
            [only] => OpenedMenu::OnlyChoice(replacement.with_finished(&only.text)),
            _ => {
                let shared_prefix = replacement.longer_prefix();
                OpenedMenu::Menu(Self {
                    typed,
                    found,
                    shared_prefix,
                    selected: None,
                })
            }
        }
    }

    pub fn move_selection(&mut self, direction: MenuMove) {
        let count = self.found.items.len();
        let last = count - 1;
        self.selected = Some(match direction {
            MenuMove::Next => self.selected.map_or(0, |selected| (selected + 1) % count),
            MenuMove::Previous => self
                .selected
                .and_then(|selected| selected.checked_sub(1))
                .unwrap_or(last),
        });
    }

    pub fn select(&mut self, position: usize) {
        self.selected = Some(position).filter(|position| *position < self.found.items.len());
    }

    pub fn shown_text(&self) -> TypedText {
        let chosen = self
            .selected
            .and_then(|selected| self.found.items.get(selected));
        let text = chosen.map_or(&self.shared_prefix, |completion| &completion.text);
        self.replacement().with(text)
    }

    pub fn text_without_choice(&self) -> TypedText {
        self.replacement().with(&self.shared_prefix)
    }

    pub fn list(&self) -> CompletionList {
        CompletionList {
            entries: self.found.items.clone(),
            selected: self.selected,
            shared_prefix: self.shared_prefix.clone(),
        }
    }

    const fn replacement(&self) -> Replacement<'_> {
        Replacement {
            typed: &self.typed,
            found: &self.found,
        }
    }
}

struct Replacement<'menu> {
    typed: &'menu TypedText,
    found: &'menu FoundCompletions,
}

impl Replacement<'_> {
    fn with(&self, replacement: &str) -> TypedText {
        let characters = self.typed.text.chars();
        let before: String = characters.clone().take(self.found.start).collect();
        let after: String = characters
            .skip(self.found.start + self.found.length)
            .collect();
        TypedText {
            text: format!("{before}{replacement}{after}"),
            cursor: self.found.start + replacement.chars().count(),
        }
    }

    fn with_finished(&self, replacement: &str) -> TypedText {
        let completed = self.with(replacement);
        let is_at_end = completed.cursor == completed.text.chars().count();
        let is_folder = replacement.ends_with(FOLDER_ENDINGS);
        if is_folder || !is_at_end {
            return completed;
        }
        TypedText {
            text: format!("{} ", completed.text),
            cursor: completed.cursor + 1,
        }
    }

    fn longer_prefix(&self) -> String {
        let typed: String = self
            .typed
            .text
            .chars()
            .skip(self.found.start)
            .take(self.found.length)
            .collect();
        let shared = shared_prefix(self.found.items.iter().map(|item| item.text.as_str()));
        if shared.chars().count() > typed.chars().count() {
            return shared;
        }
        typed
    }
}

fn shared_prefix<'text>(mut texts: impl Iterator<Item = &'text str>) -> String {
    let first = texts.next().unwrap_or_default();
    texts.fold(first.to_string(), |shared, text| {
        shared
            .chars()
            .zip(text.chars())
            .take_while(|(expected, found)| is_same_letter(*expected, *found))
            .map(|(expected, found)| shared_letter(expected, found))
            .collect()
    })
}

fn shared_letter(first: char, second: char) -> String {
    if first == second {
        return first.into();
    }
    first.to_lowercase().collect()
}

fn is_same_letter(first: char, second: char) -> bool {
    first.to_lowercase().eq(second.to_lowercase())
}
