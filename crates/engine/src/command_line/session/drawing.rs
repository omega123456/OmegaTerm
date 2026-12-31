use std::sync::Arc;
use std::time::Instant;

use super::PaneSession;
use super::stages::{Stage, Submission};
use crate::command_line::hidden_fish::HiddenFish;
use crate::contract::events::PaneEvent;
use crate::contract::snapshot::{
    CommandLineSnapshot, Cursor, PaneSnapshot, SearchResults, TextArea,
};
use crate::terminal::drawing_pace::DrawingPace;
use crate::terminal::emulator::Reaction;
use crate::terminal::search::Search;
use crate::terminal::selection;
use crate::terminal::view::{ContentHeight, OutputRows, VisibleLines, Window, WindowPlace};

const RUN_TYPED_COMMAND: &[u8] = b"\r";

#[derive(Default)]
pub struct PaneView {
    pub prompt: String,
    pub reading_from: Option<i32>,
    pub window: Window,
    pub search: Option<Search>,
    pub selected_area: Option<TextArea>,
    pub waiting_submission: Option<Submission>,
    pub runs_when_drawn: bool,
    frozen_command_line: Option<CommandLineSnapshot>,
    pace: DrawingPace,
    output_rows: OutputRows,
    last_snapshot: Option<Arc<PaneSnapshot>>,
}

impl PaneView {
    pub fn drawing_due(&self) -> Option<Instant> {
        self.pace.due()
    }

    pub fn next_search(&self) -> Option<Instant> {
        self.search.as_ref().and_then(Search::next_search)
    }

    pub fn note_change(&mut self) {
        self.pace.note_change(Instant::now());
    }

    pub fn scroll_to(&mut self, lines_below: usize) {
        if self.window.scroll.lines_below == lines_below {
            return;
        }
        self.reading_from = self.window.line_with_lines_below(lines_below);
        self.pace.note_scroll(Instant::now());
    }

    pub fn note_output(&mut self, reaction: &Reaction, history_lines: usize) {
        let scrolled = i32::try_from(reaction.scrolled_lines).unwrap_or(i32::MAX);
        self.reading_from = self.reading_from.map(|line| line.saturating_sub(scrolled));
        if let Some(search) = &mut self.search {
            search.note_output(reaction, history_lines);
        }
    }

    pub fn note_new_size(&mut self) {
        if let Some(search) = &mut self.search {
            search.note_new_layout();
        }
    }

    pub fn freeze(&mut self, fish: Option<&mut HiddenFish>) {
        let is_already_frozen = self.frozen_command_line.is_some();
        if let Some(fish) = fish.filter(|_| !is_already_frozen) {
            self.frozen_command_line = Some(fish.snapshot());
        }
    }

    pub fn thaw(&mut self) {
        self.frozen_command_line = None;
    }
}

impl PaneSession {
    pub(super) fn note_change(&mut self) {
        self.view.note_change();
    }

    pub(super) fn draw_when_due(&mut self, now: Instant) {
        if !self.view.pace.take_due_change(now) {
            return;
        }
        let snapshot = Arc::new(self.snapshot());
        self.run_first_command_when_typed();
        if self.view.last_snapshot.as_ref() == Some(&snapshot) {
            return;
        }
        self.view.last_snapshot = Some(Arc::clone(&snapshot));
        self.events.send(PaneEvent::ScreenChanged(snapshot));
    }

    fn run_first_command_when_typed(&mut self) {
        let is_typed = self.view.runs_when_drawn && self.is_fish_showing_prompt();
        let fish = self.levels.current_mut().fish.as_mut();
        let Some(fish) = fish.filter(|_| is_typed) else {
            return;
        };
        fish.press(RUN_TYPED_COMMAND.into());
        self.view.runs_when_drawn = false;
        self.expects_submission |= self.repeated_login.is_some();
    }

    fn is_fish_showing_prompt(&self) -> bool {
        let has_submitted = self.view.waiting_submission.is_some();
        !has_submitted && self.levels.current().is_fish_showing_prompt()
    }

    fn command_line(&mut self) -> Option<CommandLineSnapshot> {
        if self.is_fish_showing_prompt() {
            self.view.thaw();
        }
        if let Some(frozen) = &self.view.frozen_command_line {
            return Some(frozen.clone());
        }
        let level = self.levels.current_mut();
        let is_typing = matches!(level.stage, Stage::Typing);
        let fish = level
            .fish
            .as_mut()
            .filter(|fish| is_typing && fish.has_current_prompt())?;
        let mut command_line = fish.snapshot();
        command_line.completions = level.completing.menu().map(|menu| menu.list());
        Some(command_line)
    }

    fn snapshot(&mut self) -> PaneSnapshot {
        let mut command_line = self.command_line();
        let window = self.window(command_line.as_ref());
        self.view.window = window;
        self.view.reading_from = window.line_with_lines_below(window.scroll.lines_below);
        if let Some(command_line) = &mut command_line {
            keep_visible_rows(command_line, &window);
        }
        let output_cursor = self
            .shell
            .emulator
            .shown_cursor()
            .filter(|_| command_line.is_none())
            .and_then(|cursor| window.output_cursor(cursor));
        let output_rows = self
            .view
            .output_rows
            .rows(&mut self.shell.emulator, &window);
        PaneSnapshot {
            size: self.setup.size,
            output_rows,
            output_cursor,
            command_line,
            scroll: window.scroll,
            modes: self.shell.emulator.program_modes(),
            selection: self.selected_cells(),
            search: self.search_results(),
        }
    }

    pub(super) fn refresh_window(&mut self) {
        let command_line = self.command_line();
        self.view.window = self.window(command_line.as_ref());
    }

    fn window(&self, command_line: Option<&CommandLineSnapshot>) -> Window {
        let content = ContentHeight {
            output_rows: self.output_height(command_line.is_some()),
            command_line_rows: command_line.map_or(0, |line| line.rows.len()),
        };
        let place = WindowPlace {
            visible_rows: self.setup.size.rows.into(),
            history_lines: self.shell.emulator.history_lines(),
            reading_from: self.view.reading_from,
        };
        Window::new(&place, content)
    }

    pub(super) fn has_output_above_prompt(&self) -> bool {
        self.output_height(true) > 0
    }

    fn output_height(&self, has_command_line: bool) -> usize {
        let emulator = &self.shell.emulator;
        if emulator.has_alternate_screen() {
            return self.setup.size.rows.into();
        }
        if !has_command_line {
            return emulator.rows_with_content().max(emulator.cursor_row() + 1);
        }
        if self.levels.current().adapter.shows_prompt_line() {
            return emulator.first_row_of_cursor_line();
        }
        emulator.rows_with_content().max(emulator.cursor_row())
    }

    pub(super) fn visible_output(&self) -> VisibleLines {
        VisibleLines {
            area: TextArea::Output,
            first_line: self.view.window.first_line,
            rows: self.view.window.output_rows,
            columns: self.setup.size.columns.into(),
        }
    }

    pub(super) fn visible_command_line(&self) -> Option<VisibleLines> {
        let fish = self.levels.current().fish.as_ref()?;
        let first_row = fish.first_row() + self.view.window.first_command_line_row;
        Some(VisibleLines {
            area: TextArea::CommandLine,
            first_line: i32::try_from(first_row).ok()?,
            rows: self.view.window.command_line_rows,
            columns: self.setup.size.columns.into(),
        })
    }

    fn selected_cells(&self) -> Option<crate::contract::snapshot::CellRange> {
        match self.view.selected_area? {
            TextArea::Output => {
                let selection = selection::range(&self.shell.emulator)?;
                self.visible_output().selected_cells(selection)
            }
            TextArea::CommandLine => {
                let selection = selection::range(self.levels.current().fish.as_ref()?.emulator())?;
                self.visible_command_line()?.selected_cells(selection)
            }
        }
    }

    fn search_results(&self) -> Option<SearchResults> {
        let search = self.view.search.as_ref()?;
        Some(self.visible_output().search_results(search))
    }
}

fn keep_visible_rows(command_line: &mut CommandLineSnapshot, window: &Window) {
    let first = window.first_command_line_row;
    let end = first + window.command_line_rows;
    command_line.rows = command_line.rows[first..end].to_vec();
    command_line.cursor = command_line
        .cursor
        .filter(|cursor| (first..end).contains(&cursor.visible_row))
        .map(|cursor| Cursor {
            visible_row: cursor.visible_row - first,
            ..cursor
        });
}
