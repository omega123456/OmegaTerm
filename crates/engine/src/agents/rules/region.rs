use std::ops::Range;

use serde::Deserialize;
use thiserror::Error;

use crate::contract::agents::ScreenFacts;

const PROMPT_MARKER: &str = "›";
const PROMPT_MARKER_BEFORE_TEXT: &str = "› ";
const BLOCK_MARKERS: [char; 4] = ['•', '■', '✗', '✓'];
const RULE_CHARACTER: char = '─';
const SHORTEST_RULE_BEFORE_TEXT: usize = 3;
const LINE_BREAK: char = '\n';

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(try_from = "String")]
pub(super) enum Region {
    #[default]
    WholeRecent,
    WholeRecentWithoutCurrentPromptMarker,
    BottomLines(usize),
    BottomNonEmptyLines(usize),
    TopNonEmptyLines(usize),
    AfterLastPromptMarker,
    BeforeCurrentPromptMarker,
    CurrentPromptBlockMarker,
    AfterCurrentPromptBlockMarker,
    PromptBoxBody,
    AbovePromptBox,
    LastNonEmptyAbovePromptBox,
    AfterLastHorizontalRule,
    Title,
    Progress,
}

#[derive(Clone, Debug, Eq, Error, PartialEq)]
#[error("there is no screen region called \"{0}\"")]
pub(super) struct UnknownRegion(String);

impl TryFrom<String> for Region {
    type Error = UnknownRegion;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        let trimmed_name = name.trim();
        named_region(trimmed_name)
            .or_else(|| counted_region(trimmed_name))
            .ok_or(UnknownRegion(name))
    }
}

fn named_region(name: &str) -> Option<Region> {
    match name {
        "whole_recent" => Some(Region::WholeRecent),
        "whole_recent_without_current_prompt_marker" => {
            Some(Region::WholeRecentWithoutCurrentPromptMarker)
        }
        "after_last_prompt_marker" => Some(Region::AfterLastPromptMarker),
        "before_current_prompt_marker" => Some(Region::BeforeCurrentPromptMarker),
        "current_prompt_block_marker" => Some(Region::CurrentPromptBlockMarker),
        "after_current_prompt_block_marker" => Some(Region::AfterCurrentPromptBlockMarker),
        "prompt_box_body" => Some(Region::PromptBoxBody),
        "above_prompt_box" => Some(Region::AbovePromptBox),
        "last_non_empty_above_prompt_box" => Some(Region::LastNonEmptyAbovePromptBox),
        "after_last_horizontal_rule" => Some(Region::AfterLastHorizontalRule),
        "osc_title" => Some(Region::Title),
        "osc_progress" => Some(Region::Progress),
        _ => None,
    }
}

fn counted_region(name: &str) -> Option<Region> {
    let (kind, count) = name.strip_suffix(')')?.split_once('(')?;
    let line_count = count.parse().ok()?;
    match kind {
        "bottom_lines" => Some(Region::BottomLines(line_count)),
        "bottom_non_empty_lines" => Some(Region::BottomNonEmptyLines(line_count)),
        "top_non_empty_lines" => Some(Region::TopNonEmptyLines(line_count)),
        _ => None,
    }
}

impl Region {
    const fn is_single_line(self) -> bool {
        matches!(
            self,
            Self::CurrentPromptBlockMarker | Self::LastNonEmptyAbovePromptBox
        )
    }
}

pub(super) struct Screen<'a> {
    text: String,
    line_ranges: Vec<Range<usize>>,
    title: &'a str,
    progress_code: &'a str,
}

impl<'a> Screen<'a> {
    pub(super) fn new(facts: &'a ScreenFacts) -> Self {
        let mut screen = Self {
            text: String::new(),
            line_ranges: Vec::with_capacity(facts.live_bottom.lines.len()),
            title: &facts.title,
            progress_code: &facts.progress_code,
        };
        facts
            .live_bottom
            .lines
            .iter()
            .for_each(|line| screen.add_line(line.trim_end()));
        screen
    }

    fn add_line(&mut self, line: &str) {
        if !self.line_ranges.is_empty() {
            self.text.push(LINE_BREAK);
        }
        let start = self.text.len();
        self.text.push_str(line);
        self.line_ranges.push(start..self.text.len());
    }

    pub(super) fn text_in(&self, region: Region) -> &str {
        match region {
            Region::Title => self.title,
            Region::Progress => self.progress_code,
            _ if region.is_single_line() => self
                .text_of(self.lines_in(region))
                .trim_end_matches(LINE_BREAK),
            _ => self.text_of(self.lines_in(region)),
        }
    }

    fn lines_in(&self, region: Region) -> Range<usize> {
        let end = self.line_count();
        match region {
            Region::WholeRecent | Region::Title | Region::Progress => 0..end,
            Region::WholeRecentWithoutCurrentPromptMarker => {
                self.current_prompt().map_or(0..end, |_| 0..0)
            }
            Region::BottomLines(count) => end.saturating_sub(count)..end,
            Region::BottomNonEmptyLines(count) => self
                .non_empty_lines()
                .rev()
                .take(count)
                .last()
                .map_or(0..0, |first| first..end),
            Region::TopNonEmptyLines(count) => self
                .non_empty_lines()
                .take(count)
                .last()
                .map_or(0..0, |last| 0..last + 1),
            Region::AfterLastPromptMarker => self
                .last_line_where(is_prompt)
                .map_or(0..end, |prompt| prompt + 1..end),
            Region::BeforeCurrentPromptMarker => {
                self.current_prompt().map_or(0..end, |prompt| 0..prompt)
            }
            Region::CurrentPromptBlockMarker => self
                .current_prompt_block()
                .map_or(0..0, |block| block..block + 1),
            Region::AfterCurrentPromptBlockMarker => {
                self.current_prompt_block().map_or(0..0, |block| block..end)
            }
            Region::PromptBoxBody => self.prompt_box_body(),
            Region::AbovePromptBox => self.above_prompt_box(),
            Region::LastNonEmptyAbovePromptBox => {
                self.last_non_empty_line_in(self.above_prompt_box())
            }
            Region::AfterLastHorizontalRule => self
                .last_line_where(is_horizontal_rule)
                .map_or(0..end, |rule| rule + 1..end),
        }
    }

    fn line_count(&self) -> usize {
        self.line_ranges.len()
    }

    fn line(&self, number: usize) -> &str {
        &self.text[self.line_ranges[number].clone()]
    }

    fn text_of(&self, lines: Range<usize>) -> &str {
        &self.text[self.start_of(lines.start)..self.start_of(lines.end)]
    }

    fn start_of(&self, line_number: usize) -> usize {
        self.line_ranges
            .get(line_number)
            .map_or(self.text.len(), |line| line.start)
    }

    fn non_empty_lines(&self) -> impl DoubleEndedIterator<Item = usize> {
        (0..self.line_count()).filter(|number| !self.line(*number).trim().is_empty())
    }

    fn last_line_where(&self, is_wanted: impl Fn(&str) -> bool) -> Option<usize> {
        (0..self.line_count())
            .rev()
            .find(|number| is_wanted(self.line(*number)))
    }

    fn current_prompt(&self) -> Option<usize> {
        let prompt = self.last_line_where(is_prompt)?;
        let newest_block = self.last_line_where(is_block_start);
        let is_outdated = newest_block.is_some_and(|block| block > prompt);
        (!is_outdated).then_some(prompt)
    }

    fn current_prompt_block(&self) -> Option<usize> {
        self.current_prompt()?;
        self.last_line_where(is_block_start)
    }

    fn prompt_box_top(&self) -> Option<usize> {
        let bottom = self.last_line_where(is_horizontal_rule)?;
        (0..bottom)
            .rev()
            .find(|number| is_horizontal_rule(self.line(*number)))
    }

    fn prompt_box_body(&self) -> Range<usize> {
        let bottom = self.last_line_where(is_horizontal_rule);
        match (self.prompt_box_top(), bottom) {
            (Some(top), Some(bottom)) => top + 1..bottom,
            _ => 0..0,
        }
    }

    fn above_prompt_box(&self) -> Range<usize> {
        0..self.prompt_box_top().unwrap_or(self.line_count())
    }

    fn last_non_empty_line_in(&self, lines: Range<usize>) -> Range<usize> {
        self.non_empty_lines()
            .rev()
            .find(|number| lines.contains(number))
            .map_or(0..0, |line| line..line + 1)
    }
}

fn is_prompt(line: &str) -> bool {
    line == PROMPT_MARKER || line.starts_with(PROMPT_MARKER_BEFORE_TEXT)
}

fn is_block_start(line: &str) -> bool {
    line.starts_with(BLOCK_MARKERS)
}

fn is_horizontal_rule(line: &str) -> bool {
    let trimmed_line = line.trim();
    let text_after_rule = trimmed_line.trim_start_matches(RULE_CHARACTER);
    let rule_length = trimmed_line.chars().count() - text_after_rule.chars().count();
    let has_only_a_rule = rule_length > 0 && text_after_rule.is_empty();
    has_only_a_rule || rule_length >= SHORTEST_RULE_BEFORE_TEXT
}
