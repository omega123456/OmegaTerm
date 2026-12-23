use std::cell::OnceCell;

use serde::Deserialize;
use thiserror::Error;

use super::pattern::Pattern;

#[derive(Debug, Error)]
pub enum CheckError {
    #[error("a check has nothing to look for")]
    Empty,
    #[error("a pattern is not valid: {0}")]
    InvalidPattern(#[from] regex::Error),
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct CheckText {
    pub(super) contains: Vec<String>,
    pub(super) regex: Vec<String>,
    pub(super) line_regex: Vec<String>,
    pub(super) all: Vec<Self>,
    pub(super) any: Vec<Self>,
    pub(super) not: Vec<Self>,
}

impl CheckText {
    fn looks_for_something(&self) -> bool {
        let has_own_checks =
            !self.contains.is_empty() || !self.regex.is_empty() || !self.line_regex.is_empty();
        has_own_checks || !self.all.is_empty() || !self.any.is_empty()
    }
}

#[derive(Debug)]
pub(super) struct Check {
    lowercase_texts: Vec<String>,
    patterns: Vec<Pattern>,
    line_patterns: Vec<Pattern>,
    all: Vec<Self>,
    any: Vec<Self>,
    not: Vec<Self>,
}

impl Check {
    pub(super) fn new(text: &CheckText) -> Result<Self, CheckError> {
        if !text.looks_for_something() {
            return Err(CheckError::Empty);
        }
        Self::compile(text)
    }

    fn compile(text: &CheckText) -> Result<Self, CheckError> {
        Ok(Self {
            lowercase_texts: text
                .contains
                .iter()
                .map(|part| part.to_lowercase())
                .collect(),
            patterns: compile_patterns(&text.regex)?,
            line_patterns: compile_patterns(&text.line_regex)?,
            all: text.all.iter().map(Self::new).collect::<Result<_, _>>()?,
            any: text.any.iter().map(Self::new).collect::<Result<_, _>>()?,
            not: text
                .not
                .iter()
                .map(Self::new_exclusion)
                .collect::<Result<_, _>>()?,
        })
    }

    fn new_exclusion(text: &CheckText) -> Result<Self, CheckError> {
        let excludes_something = text.looks_for_something() || !text.not.is_empty();
        if !excludes_something {
            return Err(CheckError::Empty);
        }
        Self::compile(text)
    }

    pub(super) fn matches(&self, text: &RegionText<'_>) -> bool {
        self.finds_own_texts(text) && self.nested_checks_match(text)
    }

    fn finds_own_texts(&self, text: &RegionText<'_>) -> bool {
        self.lowercase_texts
            .iter()
            .all(|part| text.lowercase().contains(part.as_str()))
            && self
                .patterns
                .iter()
                .all(|pattern| pattern.is_match(text.original))
            && self
                .line_patterns
                .iter()
                .all(|pattern| text.original.lines().any(|line| pattern.is_match(line)))
    }

    fn nested_checks_match(&self, text: &RegionText<'_>) -> bool {
        let is_any_satisfied =
            self.any.is_empty() || self.any.iter().any(|check| check.matches(text));
        is_any_satisfied
            && self.all.iter().all(|check| check.matches(text))
            && !self.not.iter().any(|check| check.matches(text))
    }
}

fn compile_patterns(patterns: &[String]) -> Result<Vec<Pattern>, regex::Error> {
    patterns
        .iter()
        .map(|pattern| Pattern::new(pattern))
        .collect()
}

pub(super) struct RegionText<'a> {
    original: &'a str,
    lowercase: OnceCell<String>,
}

impl<'a> RegionText<'a> {
    pub(super) const fn new(original: &'a str) -> Self {
        Self {
            original,
            lowercase: OnceCell::new(),
        }
    }

    fn lowercase(&self) -> &str {
        self.lowercase.get_or_init(|| self.original.to_lowercase())
    }
}
