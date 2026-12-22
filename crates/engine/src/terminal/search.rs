use std::time::{Duration, Instant};

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Direction, Point};
use alacritty_terminal::term::search::{Match, RegexIter, RegexSearch};

use super::emulator::Emulator;

const TIME_BETWEEN_SEARCHES: Duration = Duration::from_millis(200);

pub struct Search {
    pattern: RegexSearch,
    matches: Vec<Match>,
    current: Option<usize>,
    searched: Instant,
    is_outdated: bool,
}

impl Search {
    pub fn start(text: &str, output: &Emulator) -> Option<Self> {
        if text.is_empty() {
            return None;
        }
        let mut pattern = RegexSearch::new(&regex::escape(text)).ok()?;
        let matches = find_all(&mut pattern, output);
        let current = matches.len().checked_sub(1);
        Some(Self {
            pattern,
            matches,
            current,
            searched: Instant::now(),
            is_outdated: false,
        })
    }

    pub fn matches(&self) -> &[Match] {
        &self.matches
    }

    pub fn current_match(&self) -> Option<&Match> {
        self.matches.get(self.current?)
    }

    pub fn current_number(&self) -> usize {
        self.current.map_or(0, |current| current + 1)
    }

    pub fn go_to_next(&mut self) {
        let next = self.current.map_or(0, |current| current + 1);
        self.current = self.has_matches().then(|| next % self.matches.len());
    }

    pub fn go_to_previous(&mut self) {
        let last = self.matches.len().checked_sub(1);
        self.current = self
            .current
            .and_then(|current| current.checked_sub(1))
            .or(last);
    }

    const fn has_matches(&self) -> bool {
        !self.matches.is_empty()
    }

    pub fn note_output(&mut self, scrolled_lines: usize) {
        self.is_outdated = true;
        let scrolled_lines = i32::try_from(scrolled_lines).unwrap_or(i32::MAX);
        for found in &mut self.matches {
            *found = moved_up(found, scrolled_lines);
        }
    }

    pub fn note_new_layout(&mut self) {
        self.is_outdated = true;
        self.matches.clear();
    }

    pub fn next_search(&self) -> Option<Instant> {
        self.is_outdated
            .then(|| self.searched + TIME_BETWEEN_SEARCHES)
    }

    pub fn search_again(&mut self, output: &Emulator) {
        let earlier_place = self.current_match().map(|found| *found.start());
        self.matches = find_all(&mut self.pattern, output);
        self.current = earlier_place
            .and_then(|place| {
                self.matches
                    .iter()
                    .position(|found| *found.start() >= place)
            })
            .or_else(|| self.matches.len().checked_sub(1));
        self.searched = Instant::now();
        self.is_outdated = false;
    }
}

fn find_all(pattern: &mut RegexSearch, output: &Emulator) -> Vec<Match> {
    let term = output.term();
    let first = Point::new(term.topmost_line(), Column(0));
    let last = Point::new(term.bottommost_line(), term.last_column());
    RegexIter::new(first, last, Direction::Right, term, pattern).collect()
}

fn moved_up(found: &Match, lines: i32) -> Match {
    let up = |point: &Point| Point::new(point.line - lines, point.column);
    up(found.start())..=up(found.end())
}
