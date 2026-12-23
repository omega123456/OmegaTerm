use std::time::Duration;

use gpui::{
    Context, MouseButton as PressedButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Point, Task,
};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::input::{Modifiers, MouseAction, MouseButton, MouseInput};
use omegaterm_engine::contract::requests::{
    PaneRequest, ScrollMove, SelectionRequest, SelectionUnit,
};
use omegaterm_engine::contract::settings::RightClick;
use omegaterm_engine::contract::snapshot::{GridPoint, MouseReporting, TextArea};

use super::cell_colours::role_of;
use super::keys;
use super::messages::PaneMessage;
use super::pane::TerminalPane;

const TIME_BETWEEN_EDGE_SCROLLS: Duration = Duration::from_millis(40);
const BLANK: char = ' ';

#[derive(Clone, Copy, Debug, PartialEq)]
enum PressedPointer {
    Selecting(SelectionDrag),
    GivenToProgram(MouseButton),
    MovingScrollbar { grabbed_at: Pixels },
    OpeningLink,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct SelectionDrag {
    start: GridPoint,
    unit: SelectionUnit,
    has_moved: bool,
}

impl SelectionDrag {
    fn selects_text(&self) -> bool {
        self.has_moved || self.unit != SelectionUnit::Character
    }
}

#[derive(Default)]
pub struct PointerState {
    pub position: Option<Point<Pixels>>,
    pressed: Option<PressedPointer>,
    last_place_told: Option<GridPoint>,
    edge_scrolling: Option<Task<()>>,
}

impl PointerState {
    pub const fn is_moving_scrollbar(&self) -> bool {
        matches!(self.pressed, Some(PressedPointer::MovingScrollbar { .. }))
    }
}

impl TerminalPane {
    pub(super) fn press_pointer(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        self.pointer.position = Some(event.position);
        if self.is_picking_colours {
            self.choose_colour_role(event, cx);
            return;
        }
        self.pointer.pressed = match event.button {
            PressedButton::Left => self.press_left(event),
            PressedButton::Right => self.press_right(event, cx),
            PressedButton::Middle => self.give_press_to_program(MouseButton::Middle, event),
            PressedButton::Navigate(_) => None,
        };
        cx.notify();
    }

    fn press_left(&mut self, event: &MouseDownEvent) -> Option<PressedPointer> {
        if let Some(grabbed_at) = self.grab_scrollbar(event.position) {
            return Some(PressedPointer::MovingScrollbar { grabbed_at });
        }
        if self.is_on_link(event.position, event.modifiers) {
            return Some(PressedPointer::OpeningLink);
        }
        self.give_press_to_program(MouseButton::Left, event)
            .or_else(|| self.start_selection(event))
    }

    fn press_right(
        &mut self,
        event: &MouseDownEvent,
        cx: &mut Context<Self>,
    ) -> Option<PressedPointer> {
        let given = self.give_press_to_program(MouseButton::Right, event);
        if given.is_some() {
            return given;
        }
        let pastes = self.look.settings.mouse.right_click == RightClick::Paste;
        if pastes && !event.modifiers.shift {
            self.copy_selection_or_paste(cx);
            return None;
        }
        cx.emit(PaneMessage::AsksForMenu {
            position: event.position,
        });
        None
    }

    fn copy_selection_or_paste(&self, cx: &mut Context<Self>) {
        let copies_by_itself = self.look.settings.mouse.copy_on_select;
        if copies_by_itself || !self.has_selection() {
            self.paste_from_clipboard(cx);
            return;
        }
        self.copy();
        self.clear_selection();
    }

    fn give_press_to_program(
        &self,
        button: MouseButton,
        event: &MouseDownEvent,
    ) -> Option<PressedPointer> {
        let place = self.place_at(event.position)?;
        let modifiers = keys::modifiers(event.modifiers);
        if !self.goes_to_program(place, modifiers) {
            return None;
        }
        self.send(PaneRequest::UseMouse(MouseInput {
            action: MouseAction::Press(button),
            point: place,
            modifiers,
        }));
        Some(PressedPointer::GivenToProgram(button))
    }

    pub(super) fn goes_to_program(&self, place: GridPoint, modifiers: Modifiers) -> bool {
        let uses_mouse = self.snapshot.modes.mouse != MouseReporting::Off;
        let is_output = place.area == TextArea::Output && self.snapshot.command_line.is_none();
        uses_mouse && is_output && !modifiers.shift
    }

    fn start_selection(&self, event: &MouseDownEvent) -> Option<PressedPointer> {
        let start = self.place_at(event.position)?;
        let unit = selection_unit(event.click_count);
        self.send(PaneRequest::Select(SelectionRequest::Start {
            point: start,
            unit,
        }));
        Some(PressedPointer::Selecting(SelectionDrag {
            start,
            unit,
            has_moved: false,
        }))
    }

    pub(super) fn move_pointer(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        self.pointer.position = Some(event.position);
        match self.pointer.pressed {
            None => self.hover(event, cx),
            Some(PressedPointer::Selecting(drag)) => self.extend_selection(drag, cx),
            Some(PressedPointer::GivenToProgram(button)) => {
                self.tell_program_of_move(MouseAction::Drag(button), event);
            }
            Some(PressedPointer::MovingScrollbar { grabbed_at }) => {
                self.move_scrollbar(event.position.y - grabbed_at);
            }
            Some(PressedPointer::OpeningLink) => {}
        }
    }

    fn hover(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if !self.scrollbar.is_pointed_at {
            self.forget_link(cx);
            return;
        }
        self.look_for_link(event.modifiers, cx);
        if self.snapshot.modes.mouse == MouseReporting::Everything {
            self.tell_program_of_move(MouseAction::Move, event);
        }
    }

    fn tell_program_of_move(&mut self, action: MouseAction, event: &MouseMoveEvent) {
        let Some(point) = self.place_at(event.position) else {
            return;
        };
        let modifiers = keys::modifiers(event.modifiers);
        let is_new_place = self.pointer.last_place_told != Some(point);
        if is_new_place && self.goes_to_program(point, modifiers) {
            self.pointer.last_place_told = Some(point);
            self.send(PaneRequest::UseMouse(MouseInput {
                action,
                point,
                modifiers,
            }));
        }
    }

    fn extend_selection(&mut self, drag: SelectionDrag, cx: &mut Context<Self>) {
        let Some(place) = self.pointer.position.and_then(|at| self.place_at(at)) else {
            return;
        };
        if place != drag.start || drag.has_moved {
            self.pointer.pressed = Some(PressedPointer::Selecting(SelectionDrag {
                has_moved: true,
                ..drag
            }));
            self.send(PaneRequest::Select(SelectionRequest::ExtendTo(place)));
        }
        if self.edge_scroll().is_some() && self.pointer.edge_scrolling.is_none() {
            self.pointer.edge_scrolling = Some(keep_scrolling_at_edge(cx));
        }
    }

    fn edge_scroll(&self) -> Option<ScrollMove> {
        let text = self.drawing.grid.as_ref()?.bounds;
        let is_selecting = matches!(self.pointer.pressed, Some(PressedPointer::Selecting(_)));
        let position = self.pointer.position.filter(|_| is_selecting)?;
        if position.y < text.top() {
            return Some(ScrollMove::LinesUp(1));
        }
        (position.y > text.bottom()).then_some(ScrollMove::LinesDown(1))
    }

    fn scroll_at_edge(&self) -> bool {
        let place = self.pointer.position.and_then(|at| self.place_at(at));
        let (Some(scroll), Some(place)) = (self.edge_scroll(), place) else {
            return false;
        };
        self.send(PaneRequest::Scroll(scroll));
        self.send(PaneRequest::Select(SelectionRequest::ExtendTo(place)));
        true
    }

    pub(super) fn release_pointer(&mut self, event: &MouseUpEvent, cx: &mut Context<Self>) {
        self.pointer.edge_scrolling = None;
        match self.pointer.pressed.take() {
            Some(PressedPointer::Selecting(drag)) => self.finish_selection(drag),
            Some(PressedPointer::GivenToProgram(button)) => {
                self.give_release_to_program(button, event);
            }
            Some(PressedPointer::OpeningLink) => self.open_link_at(event.position, cx),
            Some(PressedPointer::MovingScrollbar { .. }) => cx.notify(),
            None => {}
        }
    }

    fn finish_selection(&self, drag: SelectionDrag) {
        if !drag.selects_text() {
            self.clear_selection();
            return;
        }
        if self.look.settings.mouse.copy_on_select {
            self.copy();
        }
    }

    fn give_release_to_program(&self, button: MouseButton, event: &MouseUpEvent) {
        if let Some(point) = self.place_at(event.position) {
            self.send(PaneRequest::UseMouse(MouseInput {
                action: MouseAction::Release(button),
                point,
                modifiers: keys::modifiers(event.modifiers),
            }));
        }
    }

    pub(super) fn place_at(&self, position: Point<Pixels>) -> Option<GridPoint> {
        self.drawing
            .grid
            .as_ref()
            .map(|grid| grid.place_at(position))
    }

    fn choose_colour_role(&self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        if let Some(role) = self.colour_role_at(event.position) {
            cx.emit(PaneMessage::ColourRoleChosen(role));
        }
    }

    pub fn colour_role_at(&self, position: Point<Pixels>) -> Option<ColourRole> {
        let place = self.place_at(position)?;
        let row = self.snapshot_row(place);
        let Some(cell) = row.and_then(|row| row.cells.get(place.column)) else {
            return Some(ColourRole::Background);
        };
        let style = cell.style;
        let is_blank = cell.character == BLANK && style.underline.is_none();
        if is_blank {
            return role_of(style.background);
        }
        role_of(style.foreground)
    }
}

const fn selection_unit(click_count: usize) -> SelectionUnit {
    match click_count {
        0 | 1 => SelectionUnit::Character,
        2 => SelectionUnit::Word,
        _ => SelectionUnit::Line,
    }
}

fn keep_scrolling_at_edge(cx: &Context<TerminalPane>) -> Task<()> {
    cx.spawn(async move |pane, cx| {
        let mut is_at_edge = true;
        while is_at_edge {
            cx.background_executor()
                .timer(TIME_BETWEEN_EDGE_SCROLLS)
                .await;
            is_at_edge = pane
                .update(cx, |pane, _cx| pane.scroll_at_edge())
                .unwrap_or(false);
        }
        let _ = pane.update(cx, |pane, _cx| pane.pointer.edge_scrolling = None);
    })
}
