use std::time::Instant;

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::TermMode;

use super::PaneSession;
use super::stages::Stage;
use crate::contract::events::PaneEvent;
use crate::contract::input::{
    Key, KeyAction, KeyPress, Modifiers, MouseAction, MouseInput, NamedKey, WheelDirection,
    WheelTurn,
};
use crate::contract::requests::{ScrollMove, SearchRequest, SelectionRequest, SelectionUnit};
use crate::contract::snapshot::{GridPoint, Link, MouseReporting, TextArea};
use crate::terminal::emulator::Emulator;
use crate::terminal::links::{self, LinkFolders, OutputOrigin};
use crate::terminal::search::Search;
use crate::terminal::{mouse, selection};

const LINES_PER_WHEEL_STEP: usize = 3;

impl PaneSession {
    pub(super) fn show_latest_output(&mut self) {
        let is_selected = self.view.selected_area.is_some();
        if self.view.reading_from.is_none() && !is_selected {
            return;
        }
        self.view.reading_from = None;
        self.clear_selection();
        self.note_change();
    }

    pub(super) fn scroll(&mut self, scroll: ScrollMove) {
        self.refresh_window();
        let rows = self.setup.size.rows;
        let page = usize::from(rows).saturating_sub(1).max(1);
        let top = self.view.window.scroll.lines_out_of_sight(rows);
        let lines_below = self.view.window.scroll.lines_below;
        let target = match scroll {
            ScrollMove::LinesUp(lines) => lines_below.saturating_add(lines),
            ScrollMove::LinesDown(lines) => lines_below.saturating_sub(lines),
            ScrollMove::PageUp => lines_below + page,
            ScrollMove::PageDown => lines_below.saturating_sub(page),
            ScrollMove::ToTop => top,
            ScrollMove::ToBottom => 0,
            ScrollMove::ToLinesBelow(lines) => lines,
        };
        self.view.scroll_to(target.min(top));
    }

    pub(super) fn use_mouse(&mut self, input: MouseInput) {
        if let Some(report) = self.mouse_report(input) {
            self.shell.write(report);
            return;
        }
        if let Some(direction) = wheel_direction(input.action) {
            self.move_by_wheel(direction, LINES_PER_WHEEL_STEP);
        }
    }

    pub(super) fn turn_wheel(&mut self, turn: WheelTurn) {
        let one_step = MouseInput {
            action: wheel_action(turn.direction),
            point: turn.point,
            modifiers: turn.modifiers,
        };
        if let Some(report) = self.mouse_report(one_step) {
            self.shell.write(report.repeat(turn.steps));
            return;
        }
        self.move_by_wheel(turn.direction, turn.steps);
    }

    fn mouse_report(&self, input: MouseInput) -> Option<Vec<u8>> {
        let is_for_program = input.point.area == TextArea::Output && !self.is_at_command_line();
        mouse::encode(input, self.shell.emulator.modes()).filter(|_| is_for_program)
    }

    fn is_at_command_line(&self) -> bool {
        let level = self.levels.current();
        level.fish.is_some() && !level.stage.is_running()
    }

    fn move_by_wheel(&mut self, direction: WheelDirection, lines: usize) {
        if self.program_scrolls_with_arrow_keys() {
            self.press_in_program(&plain_press(arrow_key(direction)), lines);
            return;
        }
        self.scroll(match direction {
            WheelDirection::Up => ScrollMove::LinesUp(lines),
            WheelDirection::Down => ScrollMove::LinesDown(lines),
        });
    }

    fn program_scrolls_with_arrow_keys(&self) -> bool {
        let emulator = &self.shell.emulator;
        let has_no_mouse = emulator.program_modes().mouse == MouseReporting::Off;
        let wants_arrow_keys = emulator.modes().contains(TermMode::ALTERNATE_SCROLL);
        let is_full_screen = emulator.has_alternate_screen() && !self.is_at_command_line();
        has_no_mouse && wants_arrow_keys && is_full_screen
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
        self.view.reading_from = Some(line - middle);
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
            TextArea::CommandLine => Some(self.levels.current_mut().fish.as_mut()?.emulator_mut()),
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
        let origin = self.origin_of_output();
        let found = links::find(&self.shell.emulator, self.place_of(point), &origin)?;
        Some(Link {
            range: self.visible_output().cells(&found.cells)?,
            target: found.target,
        })
    }

    fn origin_of_output(&self) -> OutputOrigin {
        let level = self.levels.current();
        if level.has_files_elsewhere() {
            return OutputOrigin::Elsewhere;
        }
        let has_ended = matches!(level.stage, Stage::Ended(_));
        OutputOrigin::ThisComputer(LinkFolders {
            current: (!has_ended).then(|| level.facts.folder.clone()),
            home: self.home_of_shell(),
        })
    }
}

const fn wheel_direction(action: MouseAction) -> Option<WheelDirection> {
    match action {
        MouseAction::ScrollUp => Some(WheelDirection::Up),
        MouseAction::ScrollDown => Some(WheelDirection::Down),
        _ => None,
    }
}

const fn wheel_action(direction: WheelDirection) -> MouseAction {
    match direction {
        WheelDirection::Up => MouseAction::ScrollUp,
        WheelDirection::Down => MouseAction::ScrollDown,
    }
}

const fn arrow_key(direction: WheelDirection) -> NamedKey {
    match direction {
        WheelDirection::Up => NamedKey::Up,
        WheelDirection::Down => NamedKey::Down,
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
