use std::ops::Range;
use std::sync::Arc;
use std::time::Instant;

use alacritty_terminal::Term;
use alacritty_terminal::event::{Event as TerminalEvent, EventListener, WindowSize};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::cell::{Cell as TerminalCell, Flags};
use alacritty_terminal::term::{Config, Osc52, TermMode};
use alacritty_terminal::vte::ansi::{
    Color, CursorShape as RequestedShape, CursorStyle, Handler, NamedPrivateMode, PrivateMode,
    Processor, Rgb,
};
use crossbeam_channel::{Receiver, Sender, unbounded};

use super::colour_marks::{marks_prompt_symbol, numbered_colour};
use super::guarded_screen::GuardedScreen;
use super::rows::{SharedRows, is_blank, snapshot_row};
use crate::contract::colour_roles::ColourRole;
use crate::contract::colours::{Colour, ColourPalette};
use crate::contract::settings::CursorShape;
use crate::contract::snapshot::{Cursor, MouseReporting, PaneSize, ProgramModes, SnapshotRow};

const NO_REQUESTED_SHAPE: CursorStyle = CursorStyle {
    shape: RequestedShape::Hidden,
    blinking: false,
};
const ONE_LINE: Scroll = Scroll::Delta(1);
const UNKNOWN_CELL_PIXELS: u16 = 0;
const BACKGROUND_NUMBER: usize = 257;
const CURSOR_NUMBER: usize = 258;

#[derive(Clone)]
pub struct EventCollector(Sender<TerminalEvent>);

impl EventListener for EventCollector {
    fn send_event(&self, event: TerminalEvent) {
        let _ = self.0.send(event);
    }
}

struct GridSize(PaneSize);

impl Dimensions for GridSize {
    fn total_lines(&self) -> usize {
        self.screen_lines()
    }

    fn screen_lines(&self) -> usize {
        self.0.rows.into()
    }

    fn columns(&self) -> usize {
        self.0.columns.into()
    }
}

#[derive(Clone, Debug)]
pub struct EmulatorSetup {
    pub size: PaneSize,
    pub scrollback_lines: usize,
    pub palette: Arc<ColourPalette>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Reaction {
    pub replies: String,
    pub title: Option<String>,
    pub has_rung: bool,
    pub scrolled_lines: usize,
    pub has_new_layout: bool,
}

#[derive(Clone, Copy)]
struct ScreenPlace {
    lines_below: usize,
    is_alternate_screen: bool,
}

pub struct Emulator {
    term: Term<EventCollector>,
    processor: Processor,
    events: Receiver<TerminalEvent>,
    size: PaneSize,
    scrollback_lines: usize,
    palette: Arc<ColourPalette>,
    shared_rows: SharedRows,
    version: u64,
}

impl Emulator {
    pub fn new(setup: EmulatorSetup) -> Self {
        let (sender, events) = unbounded();
        let settings = terminal_settings(setup.scrollback_lines);
        Self {
            term: Term::new(settings, &GridSize(setup.size), EventCollector(sender)),
            processor: Processor::new(),
            events,
            size: setup.size,
            scrollback_lines: setup.scrollback_lines,
            palette: setup.palette,
            shared_rows: SharedRows::default(),
            version: 0,
        }
    }

    pub fn show(&mut self, bytes: &[u8]) -> Reaction {
        self.change(|processor, screen| processor.advance(screen, bytes))
    }

    pub fn unfinished_update_ends(&self) -> Option<Instant> {
        self.processor.sync_timeout().sync_timeout()
    }

    pub fn finish_update(&mut self) -> Reaction {
        self.change(|processor, screen| processor.stop_sync(screen))
    }

    fn change(
        &mut self,
        change: impl FnOnce(&mut Processor, &mut GuardedScreen<'_, EventCollector>),
    ) -> Reaction {
        self.version += 1;
        self.term.grid_mut().scroll_display(ONE_LINE);
        let place_before = self.screen_place();
        change(&mut self.processor, &mut GuardedScreen::new(&mut self.term));
        let reaction = self.movement_since(place_before);
        self.term.grid_mut().scroll_display(Scroll::Bottom);
        self.collect_events(reaction)
    }

    fn screen_place(&self) -> ScreenPlace {
        ScreenPlace {
            lines_below: self.term.grid().display_offset(),
            is_alternate_screen: self.has_alternate_screen(),
        }
    }

    fn movement_since(&self, before: ScreenPlace) -> Reaction {
        let now = self.screen_place();
        let scrolled_lines = self.lines_scrolled_since(before);
        let is_other_screen = now.is_alternate_screen != before.is_alternate_screen;
        let has_lost_history = now.lines_below < before.lines_below;
        let has_scrolled = scrolled_lines > 0;
        let has_replaced_history =
            has_scrolled && before.lines_below + scrolled_lines >= self.scrollback_lines;
        Reaction {
            scrolled_lines,
            has_new_layout: is_other_screen || has_lost_history || has_replaced_history,
            ..Reaction::default()
        }
    }

    fn lines_scrolled_since(&self, before: ScreenPlace) -> usize {
        let had_no_history = before.lines_below == 0;
        if had_no_history {
            return self.history_lines();
        }
        self.screen_place()
            .lines_below
            .saturating_sub(before.lines_below)
    }

    fn collect_events(&self, mut reaction: Reaction) -> Reaction {
        for event in self.events.try_iter() {
            self.react(event, &mut reaction);
        }
        reaction
    }

    fn react(&self, event: TerminalEvent, reaction: &mut Reaction) {
        match event {
            TerminalEvent::PtyWrite(reply) => reaction.replies.push_str(&reply),
            TerminalEvent::Title(title) => reaction.title = Some(title),
            TerminalEvent::ResetTitle => reaction.title = Some(String::new()),
            TerminalEvent::Bell => reaction.has_rung = true,
            TerminalEvent::ColorRequest(number, reply) => {
                reaction
                    .replies
                    .push_str(&reply(self.colour_numbered(number)));
            }
            TerminalEvent::TextAreaSizeRequest(reply) => {
                reaction.replies.push_str(&reply(self.window_size()));
            }
            _ => {}
        }
    }

    fn colour_numbered(&self, number: usize) -> Rgb {
        if let Some(changed) = self.term.colors()[number] {
            return changed;
        }
        let colour = u8::try_from(number).map_or_else(
            |_| self.palette.colour(role_numbered(number)),
            |number| numbered_colour(number, &self.palette),
        );
        rgb(colour)
    }

    const fn window_size(&self) -> WindowSize {
        WindowSize {
            num_lines: self.size.rows,
            num_cols: self.size.columns,
            cell_width: UNKNOWN_CELL_PIXELS,
            cell_height: UNKNOWN_CELL_PIXELS,
        }
    }

    pub fn resize(&mut self, size: PaneSize) {
        self.version += 1;
        self.size = size;
        self.term.resize(GridSize(size));
    }

    pub fn use_palette(&mut self, palette: Arc<ColourPalette>) {
        self.palette = palette;
    }

    pub fn keep_scrollback_lines(&mut self, lines: usize) {
        self.version += 1;
        self.scrollback_lines = lines;
        self.term.set_options(terminal_settings(lines));
        while self.events.try_recv().is_ok() {}
    }

    pub const fn version(&self) -> u64 {
        self.version
    }

    pub fn modes(&self) -> TermMode {
        *self.term.mode()
    }

    pub(crate) fn clear_bracketed_paste(&mut self) {
        self.term
            .unset_private_mode(PrivateMode::Named(NamedPrivateMode::BracketedPaste));
    }

    pub fn program_modes(&self) -> ProgramModes {
        let modes = self.modes();
        ProgramModes {
            has_bracketed_paste: modes.contains(TermMode::BRACKETED_PASTE),
            has_alternate_screen: self.has_alternate_screen(),
            mouse: mouse_reporting(modes),
        }
    }

    pub fn has_alternate_screen(&self) -> bool {
        self.modes().contains(TermMode::ALT_SCREEN)
    }

    pub fn history_lines(&self) -> usize {
        self.term.grid().history_size()
    }

    pub fn cursor_position(&self) -> Point {
        self.term.grid().cursor.point
    }

    pub fn is_cursor_at_line_start(&self) -> bool {
        self.cursor_position().column == Column(0)
    }

    pub fn cursor_row(&self) -> usize {
        row_number(self.cursor_position().line)
    }

    pub fn shown_cursor(&self) -> Option<Cursor> {
        let is_shown = self.modes().contains(TermMode::SHOW_CURSOR);
        is_shown.then(|| Cursor {
            visible_row: self.cursor_row(),
            column: self.cursor_position().column.0,
            requested_shape: requested_shape(self.term.cursor_style().shape),
        })
    }

    pub fn rows_with_content(&self) -> usize {
        let grid = self.term.grid();
        (0..grid.screen_lines())
            .rev()
            .find(|row| !is_blank(&grid[line_at(*row)]))
            .map_or(0, |row| row + 1)
    }

    pub fn first_row_of_cursor_line(&self) -> usize {
        let mut row = self.cursor_row();
        while row > 0 && self.is_continued(line_at(row - 1)) {
            row -= 1;
        }
        row
    }

    pub fn is_continued(&self, line: Line) -> bool {
        let last_cell = &self.term.grid()[line][self.term.last_column()];
        last_cell.flags.contains(Flags::WRAPLINE)
    }

    pub fn rows(&mut self, lines: Range<i32>) -> Vec<Arc<SnapshotRow>> {
        let grid = self.term.grid();
        let colours = self.term.colors();
        let rows = lines.map(|line| snapshot_row(&grid[Line(line)], colours));
        self.shared_rows.share(rows)
    }

    pub fn row_text(&self, line: Line) -> String {
        text_of(self.text_cells(line))
    }

    fn text_cells(&self, line: Line) -> impl Iterator<Item = &TerminalCell> {
        let row = &self.term.grid()[line];
        row[..].iter().filter(|cell| is_text_cell(cell))
    }

    fn row_text_without_prompt_symbol(&self, line: Line) -> String {
        let cells: Vec<_> = self.text_cells(line).collect();
        let Some(start) = cells.iter().position(|cell| is_prompt_symbol(cell)) else {
            return text_of(cells);
        };
        let (before, symbol_and_rest) = cells.split_at(start);
        let rest = symbol_and_rest
            .iter()
            .skip_while(|cell| is_prompt_symbol(cell))
            .skip(1);
        text_of(before.iter().chain(rest).copied())
    }

    pub fn live_text(&self) -> Vec<String> {
        (0..self.term.screen_lines())
            .map(|row| self.row_text_without_prompt_symbol(line_at(row)))
            .collect()
    }

    pub const fn term(&self) -> &Term<EventCollector> {
        &self.term
    }

    pub const fn term_mut(&mut self) -> &mut Term<EventCollector> {
        &mut self.term
    }
}

fn terminal_settings(scrollback_lines: usize) -> Config {
    Config {
        scrolling_history: scrollback_lines,
        default_cursor_style: NO_REQUESTED_SHAPE,
        kitty_keyboard: true,
        osc52: Osc52::Disabled,
        ..Config::default()
    }
}

pub fn is_text_cell(cell: &TerminalCell) -> bool {
    !cell
        .flags
        .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
}

fn is_prompt_symbol(cell: &TerminalCell) -> bool {
    cell.c != ' ' && matches!(cell.fg, Color::Spec(colour) if marks_prompt_symbol(colour))
}

fn text_of<'row>(cells: impl IntoIterator<Item = &'row TerminalCell>) -> String {
    let text: String = cells.into_iter().flat_map(cell_characters).collect();
    text.trim_end().into()
}

fn cell_characters(cell: &TerminalCell) -> impl Iterator<Item = char> {
    let combining_characters = cell.zerowidth().unwrap_or_default();
    std::iter::once(cell.c).chain(combining_characters.iter().copied())
}

pub fn line_at(row: usize) -> Line {
    Line(i32::try_from(row).unwrap_or(i32::MAX))
}

pub fn row_number(line: Line) -> usize {
    usize::try_from(line.0).unwrap_or_default()
}

const fn role_numbered(number: usize) -> ColourRole {
    match number {
        BACKGROUND_NUMBER => ColourRole::Background,
        CURSOR_NUMBER => ColourRole::Cursor,
        _ => ColourRole::Foreground,
    }
}

const fn rgb(colour: Colour) -> Rgb {
    Rgb {
        r: colour.red,
        g: colour.green,
        b: colour.blue,
    }
}

const fn mouse_reporting(modes: TermMode) -> MouseReporting {
    if modes.contains(TermMode::MOUSE_MOTION) {
        return MouseReporting::Everything;
    }
    if modes.contains(TermMode::MOUSE_DRAG) {
        return MouseReporting::ClicksAndDrags;
    }
    if modes.contains(TermMode::MOUSE_REPORT_CLICK) {
        return MouseReporting::Clicks;
    }
    MouseReporting::Off
}

const fn requested_shape(shape: RequestedShape) -> Option<CursorShape> {
    match shape {
        RequestedShape::Block => Some(CursorShape::Block),
        RequestedShape::Underline => Some(CursorShape::Underline),
        RequestedShape::Beam => Some(CursorShape::Bar),
        RequestedShape::HollowBlock => Some(CursorShape::Hollow),
        RequestedShape::Hidden => None,
    }
}
