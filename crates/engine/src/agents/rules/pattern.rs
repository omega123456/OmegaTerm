use regex::Regex;

const WORD_BOUNDARY: &str = r"\b";
const PARTS_THAT_PREVENT_THE_REMOVAL: [&str; 2] = [r"\\", r"\b{"];

#[derive(Debug)]
pub(super) struct Pattern {
    exact: Regex,
    faster_first_look: Option<Regex>,
}

impl Pattern {
    pub(super) fn new(pattern: &str) -> Result<Self, regex::Error> {
        Ok(Self {
            exact: Regex::new(pattern)?,
            faster_first_look: without_word_boundaries(pattern),
        })
    }

    pub(super) fn is_match(&self, text: &str) -> bool {
        let may_match = self
            .faster_first_look
            .as_ref()
            .is_none_or(|first_look| first_look.is_match(text));
        may_match && self.exact.is_match(text)
    }
}

fn without_word_boundaries(pattern: &str) -> Option<Regex> {
    let is_removal_unsafe = PARTS_THAT_PREVENT_THE_REMOVAL
        .iter()
        .any(|part| pattern.contains(part));
    let can_remove_them = pattern.contains(WORD_BOUNDARY) && !is_removal_unsafe;
    can_remove_them
        .then(|| pattern.replace(WORD_BOUNDARY, ""))
        .and_then(|looser_pattern| Regex::new(&looser_pattern).ok())
}
