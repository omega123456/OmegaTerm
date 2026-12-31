use std::time::Duration;

use gpui::{
    Context, CursorStyle, MouseButton as PressedButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, Task,
};
use omegaterm_engine::contract::input::{Modifiers, MouseAction, MouseButton, MouseInput};
use omegaterm_engine::contract::requests::{
    PaneRequest, ScrollMove, SelectionRequest, SelectionUnit,
};
use omegaterm_engine::contract::settings::RightClick;
use omegaterm_engine::contract::snapshot::{GridPoint, MouseReporting, TextArea};

use super::keys;
use super::messages::PaneMessage;
use super::pane::TerminalPane;

const TIME_BETWEEN_EDGE_SCROLLS: Duration = Duration::from_millis(40);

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

    pub fn is_selecting_text(&self) -> bool {
        matches!(self.pressed, Some(PressedPointer::Selecting(drag)) if drag.selects_text())
    }

    pub fn is_dragging(&self) -> bool {
        self.is_moving_scrollbar() || self.is_selecting_text()
    }
}

impl TerminalPane {
    pub(super) fn press_pointer(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        self.pointer.position = Some(event.position);
        let is_other_button = event.button != PressedButton::Left;
        if self.is_picking_colours && is_other_button {
            self.choose_pointed_colour(cx);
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
        if self.is_picking_colours {
            return self.start_selection(event);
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
        let style_before = self.pointer_style();
        let was_on_scrollbar = self.is_on_scrollbar();
        let was_dragging = self.pointer.is_dragging();
        self.pointer.position = Some(event.position);
        self.follow_pointer(event, cx);
        let looks_different = self.pointer_style() != style_before;
        let entered_or_left_scrollbar = self.is_on_scrollbar() != was_on_scrollbar;
        let drag_changed = self.pointer.is_dragging() != was_dragging;
        let needs_redraw = looks_different || entered_or_left_scrollbar || drag_changed;
        if needs_redraw {
            cx.notify();
        }
    }

    fn follow_pointer(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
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
        let was_dragging = self.pointer.is_dragging();
        self.pointer.edge_scrolling = None;
        match self.pointer.pressed.take() {
            Some(PressedPointer::Selecting(drag)) => self.finish_selection(drag, cx),
            Some(PressedPointer::GivenToProgram(button)) => {
                self.give_release_to_program(button, event);
            }
            Some(PressedPointer::OpeningLink) => self.open_link_at(event.position, cx),
            Some(PressedPointer::MovingScrollbar { .. }) | None => {}
        }
        if was_dragging {
            cx.notify();
        }
    }

    fn finish_selection(&self, drag: SelectionDrag, cx: &mut Context<Self>) {
        if !drag.selects_text() {
            self.finish_plain_click(cx);
            return;
        }
        if self.look.settings.mouse.copy_on_select {
            self.copy();
        }
    }

    fn finish_plain_click(&self, cx: &mut Context<Self>) {
        self.clear_selection();
        if self.is_picking_colours {
            self.choose_pointed_colour(cx);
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

    pub(super) fn pointer_style(&self) -> CursorStyle {
        if self.links.found().is_some() {
            return CursorStyle::PointingHand;
        }
        if self.is_on_scrollbar() {
            return CursorStyle::Arrow;
        }
        if self.is_picking_colours {
            return self.pointer_style_while_picking();
        }
        let gives_clicks_away = self.snapshot.modes.mouse != MouseReporting::Off;
        if gives_clicks_away {
            return CursorStyle::Arrow;
        }
        CursorStyle::IBeam
    }

    pub(super) fn is_on_scrollbar(&self) -> bool {
        self.shown_scrollbar()
            .is_some_and(|scrollbar| self.pointer.position.is_some_and(|at| scrollbar.covers(at)))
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
