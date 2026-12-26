use std::collections::VecDeque;
use std::ops::Range;
use std::time::{Duration, Instant};

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Direction, Line, Point};
use alacritty_terminal::term::search::{Match, RegexIter, RegexSearch};

use super::emulator::{Emulator, Reaction};

const SHORTEST_PAUSE: Duration = Duration::from_millis(200);
const PAUSE_PER_SEARCH_TIME: u32 = 10;

pub struct Search {
    pattern: RegexSearch,
    found: FoundMatches,
    earliest_next_search: Instant,
    is_outdated: bool,
}

impl Search {
    pub fn start(text: &str, output: &Emulator) -> Option<Self> {
        if text.is_empty() {
            return None;
        }
        let mut search = Self {
            pattern: RegexSearch::new(&regex::escape(text)).ok()?,
            found: FoundMatches::default(),
            earliest_next_search: Instant::now(),
            is_outdated: true,
        };
        search.search_again(output);
        Some(search)
    }

    pub fn matches_on(&self, lines: Range<i32>) -> impl Iterator<Item = Match> {
        self.found.on_lines(lines)
    }

    pub fn total(&self) -> usize {
        self.found.in_order.len()
    }

    pub fn current_match(&self) -> Option<Match> {
        self.found.current_match()
    }

    pub fn current_number(&self) -> usize {
        self.found.current.map_or(0, |current| current + 1)
    }

    pub fn go_to_next(&mut self) {
        self.found.go_to_next();
    }

    pub fn go_to_previous(&mut self) {
        self.found.go_to_previous();
    }

    pub fn note_output(&mut self, reaction: &Reaction, history_lines: usize) {
        if reaction.has_new_layout {
            self.note_new_layout();
            return;
        }
        self.is_outdated = true;
        self.found.move_up(reaction.scrolled_lines);
        self.found.forget_lines_above(history_lines);
    }

    pub fn note_new_layout(&mut self) {
        self.is_outdated = true;
        self.found = FoundMatches::default();
    }

    pub fn next_search(&self) -> Option<Instant> {
        self.is_outdated.then_some(self.earliest_next_search)
    }

    pub fn search_again(&mut self, output: &Emulator) {
        let earlier_place = self.current_match().map(|found| *found.start());
        let started = Instant::now();
        let matches = find_all(&mut self.pattern, output);
        let ended = Instant::now();
        self.found = FoundMatches::new(matches, earlier_place);
        self.earliest_next_search = ended + pause_after_search(ended - started);
        self.is_outdated = false;
    }
}

pub fn pause_after_search(search_time: Duration) -> Duration {
    SHORTEST_PAUSE.max(search_time * PAUSE_PER_SEARCH_TIME)
}

fn find_all(pattern: &mut RegexSearch, output: &Emulator) -> VecDeque<Match> {
    let term = output.term();
    let first = Point::new(term.topmost_line(), Column(0));
    let last = Point::new(term.bottommost_line(), term.last_column());
    RegexIter::new(first, last, Direction::Right, term, pattern).collect()
}

#[derive(Default)]
struct FoundMatches {
    in_order: VecDeque<Match>,
    current: Option<usize>,
    lines_scrolled_since: usize,
}

impl FoundMatches {
    fn new(in_order: VecDeque<Match>, earlier_place: Option<Point>) -> Self {
        let last = in_order.len().checked_sub(1);
        let at_earlier_place = earlier_place
            .map(|place| in_order.partition_point(|found| *found.start() < place))
            .filter(|number| *number < in_order.len());
        Self {
            in_order,
            current: at_earlier_place.or(last),
            lines_scrolled_since: 0,
        }
    }

    fn current_match(&self) -> Option<Match> {
        let found = self.in_order.get(self.current?)?;
        Some(self.where_it_is_now(found))
    }

    fn on_lines(&self, lines: Range<i32>) -> impl Iterator<Item = Match> {
        let first_line = Line(lines.start) + self.lines_scrolled_since;
        let end_line = Line(lines.end) + self.lines_scrolled_since;
        let first = self
            .in_order
            .partition_point(|found| found.end().line < first_line);
        let end = self
            .in_order
            .partition_point(|found| found.start().line < end_line);
        self.in_order
            .range(first..end)
            .map(|found| self.where_it_is_now(found))
    }

    fn where_it_is_now(&self, found: &Match) -> Match {
        let up = |point: &Point| Point::new(point.line - self.lines_scrolled_since, point.column);
        up(found.start())..=up(found.end())
    }

    fn go_to_next(&mut self) {
        let next = self.current.map_or(0, |current| current + 1);
        self.current = next.checked_rem(self.in_order.len());
    }

    fn go_to_previous(&mut self) {
        let last = self.in_order.len().checked_sub(1);
        self.current = self
            .current
            .and_then(|current| current.checked_sub(1))
            .or(last);
    }

    const fn move_up(&mut self, lines: usize) {
        self.lines_scrolled_since += lines;
    }

    fn forget_lines_above(&mut self, history_lines: usize) {
        let first_line = Line(0) - history_lines + self.lines_scrolled_since;
        let forgotten = self
            .in_order
            .partition_point(|found| found.start().line < first_line);
        self.in_order.drain(..forgotten);
        self.current = self
            .current
            .map(|current| current.saturating_sub(forgotten))
            .filter(|_| !self.in_order.is_empty());
    }
}
