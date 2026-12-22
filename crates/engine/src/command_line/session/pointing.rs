use std::time::Instant;

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::TermMode;

use super::PaneSession;
use super::stages::Stage;
use crate::contract::events::PaneEvent;
use crate::contract::input::{
    Key, KeyAction, KeyPress, Modifiers, MouseAction, MouseInput, NamedKey,
};
use crate::contract::requests::{ScrollMove, SearchRequest, SelectionRequest, SelectionUnit};
use crate::contract::snapshot::{GridPoint, Link, MouseReporting, TextArea};
use crate::terminal::emulator::Emulator;
use crate::terminal::links::{self, LinkFolders};
use crate::terminal::search::Search;
use crate::terminal::{mouse, selection};

const LINES_PER_WHEEL_STEP: usize = 3;

impl PaneSession {
    pub(super) fn show_latest_output(&mut self) {
        let is_selected = self.view.selected_area.is_some();
        if self.view.lines_below == 0 && !is_selected {
            return;
        }
        self.view.lines_below = 0;
        self.clear_selection();
        self.note_change();
    }

    pub(super) fn scroll(&mut self, scroll: ScrollMove) {
        let page = usize::from(self.setup.size.rows).saturating_sub(1).max(1);
        let lines_below = self.view.lines_below;
        let target = match scroll {
            ScrollMove::LinesUp(lines) => lines_below.saturating_add(lines),
            ScrollMove::LinesDown(lines) => lines_below.saturating_sub(lines),
            ScrollMove::PageUp => lines_below + page,
            ScrollMove::PageDown => lines_below.saturating_sub(page),
            ScrollMove::ToTop => usize::MAX,
            ScrollMove::ToBottom => 0,
            ScrollMove::ToLinesBelow(lines) => lines,
        };
        self.view.lines_below = target.min(self.shell.emulator.history_lines() + page);
        self.note_change();
    }

    pub(super) fn use_mouse(&mut self, input: MouseInput) {
        let modes = self.shell.emulator.modes();
        let is_for_program = input.point.area == TextArea::Output && !self.is_at_command_line();
        if let Some(bytes) = mouse::encode(input, modes).filter(|_| is_for_program) {
            self.shell.write(bytes);
            return;
        }
        match input.action {
            MouseAction::ScrollUp => self.turn_wheel(NamedKey::Up),
            MouseAction::ScrollDown => self.turn_wheel(NamedKey::Down),
            _ => {}
        }
    }

    fn is_at_command_line(&self) -> bool {
        self.fish.is_some() && !self.stage.is_running()
    }

    fn turn_wheel(&mut self, direction: NamedKey) {
        let emulator = &self.shell.emulator;
        let has_no_mouse = emulator.program_modes().mouse == MouseReporting::Off;
        let scrolls_with_keys = emulator.has_alternate_screen()
            && emulator.modes().contains(TermMode::ALTERNATE_SCROLL);
        if has_no_mouse && scrolls_with_keys {
            (0..LINES_PER_WHEEL_STEP).for_each(|_| self.press_key(plain_press(direction)));
            return;
        }
        self.scroll(match direction {
            NamedKey::Up => ScrollMove::LinesUp(LINES_PER_WHEEL_STEP),
            _ => ScrollMove::LinesDown(LINES_PER_WHEEL_STEP),
        });
    }

    pub(super) fn search(&mut self, request: SearchRequest) {
        match request {
            SearchRequest::Start(text) => {
                self.view.search = Search::start(&text, &self.shell.emulator);
            }
            SearchRequest::GoToNext => self.change_search(Search::go_to_next),
            SearchRequest::GoToPrevious => self.change_search(Search::go_to_previous),
            SearchRequest::Stop => self.view.search = None,
        }
        self.show_current_match();
        self.note_change();
    }

    fn change_search(&mut self, change: impl FnOnce(&mut Search)) {
        if let Some(search) = &mut self.view.search {
            change(search);
        }
    }

    fn show_current_match(&mut self) {
        let current = self.view.search.as_ref().and_then(Search::current_match);
        let Some(line) = current.map(|found| found.start().line.0) else {
            return;
        };
        let window = &self.view.window;
        let is_visible = window.output_lines().contains(&line);
        if is_visible {
            return;
        }
        let middle = i32::from(self.setup.size.rows) / 2;
        let wanted_first_line = line - middle;
        let bottom = window.first_line + i32::try_from(self.view.lines_below).unwrap_or_default();
        self.view.lines_below = usize::try_from(bottom - wanted_first_line).unwrap_or_default();
    }

    pub(super) fn search_again_when_due(&mut self, now: Instant) {
        let Some(search) = &mut self.view.search else {
            return;
        };
        if search.next_search().is_some_and(|next| next <= now) {
            search.search_again(&self.shell.emulator);
            self.note_change();
        }
    }

    pub(super) fn select(&mut self, request: SelectionRequest) {
        match request {
            SelectionRequest::Start { point, unit } => self.start_selection(point, unit),
            SelectionRequest::ExtendTo(point) => self.extend_selection(point),
            SelectionRequest::Clear => self.clear_selection(),
        }
        self.note_change();
    }

    fn start_selection(&mut self, point: GridPoint, unit: SelectionUnit) {
        self.clear_selection();
        self.view.selected_area = Some(point.area);
        let place = self.place_of(point);
        if let Some(emulator) = self.selected_emulator() {
            selection::start(emulator, place, unit);
        }
    }

    fn extend_selection(&mut self, point: GridPoint) {
        let Some(area) = self.view.selected_area else {
            return;
        };
        let place = match area {
            _ if area == point.area => self.place_of(point),
            TextArea::Output => self.last_place_of_output(),
            TextArea::CommandLine => self.place_of(GridPoint {
                area,
                visible_row: 0,
                column: 0,
            }),
        };
        if let Some(emulator) = self.selected_emulator() {
            selection::extend(emulator, place);
        }
    }

    fn last_place_of_output(&self) -> Point {
        let last_column = usize::from(self.setup.size.columns).saturating_sub(1);
        self.place_of(GridPoint {
            area: TextArea::Output,
            visible_row: usize::MAX,
            column: last_column,
        })
    }

    fn place_of(&self, point: GridPoint) -> Point {
        let lines = match point.area {
            TextArea::Output => Some(self.visible_output()),
            TextArea::CommandLine => self.visible_command_line(),
        };
        let line = lines.map_or(Line(0), |lines| lines.line_of(point.visible_row));
        let last_column = self.shell.emulator.term().last_column();
        Point::new(line, Column(point.column).min(last_column))
    }

    fn selected_emulator(&mut self) -> Option<&mut Emulator> {
        match self.view.selected_area? {
            TextArea::Output => Some(&mut self.shell.emulator),
            TextArea::CommandLine => Some(self.fish.as_mut()?.emulator_mut()),
        }
    }

    fn clear_selection(&mut self) {
        if let Some(emulator) = self.selected_emulator() {
            selection::clear(emulator);
        }
        self.view.selected_area = None;
    }

    pub(super) fn copy_selection(&mut self) {
        let text = self
            .selected_emulator()
            .and_then(|emulator| selection::text(emulator));
        if let Some(text) = text {
            self.events.send(PaneEvent::SelectionCopied(text));
        }
    }

    pub(super) fn find_link(&self, point: GridPoint) {
        let link = self.link_at(point);
        self.events.send(PaneEvent::LinkFound(link));
    }

    fn link_at(&self, point: GridPoint) -> Option<Link> {
        let is_output = point.area == TextArea::Output;
        let is_visible = point.visible_row < self.view.window.output_rows;
        if !is_output || !is_visible {
            return None;
        }
        let folders = LinkFolders {
            current: self.known_folder(),
            home: self.setup.places.home.clone(),
        };
        let found = links::find(&self.shell.emulator, self.place_of(point), &folders)?;
        Some(Link {
            range: self.visible_output().cells(&found.cells)?,
            target: found.target,
        })
    }

    fn known_folder(&self) -> Option<std::path::PathBuf> {
        let has_ended = matches!(self.stage, Stage::Ended(_));
        (!self.is_wsl() && !has_ended).then(|| self.facts.folder.clone())
    }
}

const fn plain_press(key: NamedKey) -> KeyPress {
    KeyPress {
        key: Key::Named(key),
        modifiers: Modifiers {
            control: false,
            alt: false,
            shift: false,
            command: false,
        },
        produced_text: None,
        action: KeyAction::Press,
    }
}
