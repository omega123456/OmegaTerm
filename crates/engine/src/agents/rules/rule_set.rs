use std::cmp::Reverse;

use super::check::{Check, RegionText};
use super::region::{Region, Screen};
use crate::contract::agents::ScreenFacts;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum RuleAnswer {
    NeedsYou,
    Working,
    Idle,
    KeepStatus,
    Nothing,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScreenReading {
    NeedsYou,
    Working,
    Idle,
    KeepStatus,
    Unrecognised,
}

impl From<RuleAnswer> for ScreenReading {
    fn from(answer: RuleAnswer) -> Self {
        match answer {
            RuleAnswer::NeedsYou => Self::NeedsYou,
            RuleAnswer::Working => Self::Working,
            RuleAnswer::Idle => Self::Idle,
            RuleAnswer::KeepStatus => Self::KeepStatus,
            RuleAnswer::Nothing => Self::Unrecognised,
        }
    }
}

#[derive(Debug)]
pub(super) struct Rule {
    pub(super) priority: i32,
    pub(super) region: Region,
    pub(super) check: Check,
    pub(super) answer: RuleAnswer,
}

#[derive(Debug)]
pub struct RuleSet {
    rules_by_priority: Vec<Rule>,
}

impl RuleSet {
    pub(super) fn new(mut rules: Vec<Rule>) -> Self {
        rules.sort_by_key(|rule| Reverse(rule.priority));
        Self {
            rules_by_priority: rules,
        }
    }

    pub fn can_recognise_idle(&self) -> bool {
        self.rules_by_priority
            .iter()
            .any(|rule| rule.answer == RuleAnswer::Idle)
    }

    pub fn read(&self, facts: &ScreenFacts) -> ScreenReading {
        let screen = Screen::new(facts);
        let mut texts = RegionTexts::new(&screen);
        self.rules_by_priority
            .iter()
            .find(|rule| rule.check.matches(texts.text_in(rule.region)))
            .map_or(ScreenReading::Unrecognised, |rule| rule.answer.into())
    }
}

struct RegionTexts<'a> {
    screen: &'a Screen<'a>,
    known: Vec<KnownRegion<'a>>,
}

struct KnownRegion<'a> {
    region: Region,
    text: RegionText<'a>,
}

impl<'a> RegionTexts<'a> {
    const fn new(screen: &'a Screen<'a>) -> Self {
        Self {
            screen,
            known: Vec::new(),
        }
    }

    fn text_in(&mut self, region: Region) -> &RegionText<'a> {
        let known_position = self.known.iter().position(|known| known.region == region);
        let position = known_position.unwrap_or_else(|| self.add(region));
        &self.known[position].text
    }

    fn add(&mut self, region: Region) -> usize {
        self.known.push(KnownRegion {
            region,
            text: RegionText::new(self.screen.text_in(region)),
        });
        self.known.len() - 1
    }
}
