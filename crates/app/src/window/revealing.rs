use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    Action, App, Bounds, InteractiveElement, ParentElement, Pixels, ScrollHandle, Styled, Window,
    canvas, px,
};

const KEY_THAT_MOVES_THE_FOCUS: &str = "tab";

#[derive(Action, Clone, Default, PartialEq)]
#[action(no_json, no_register)]
pub struct RevealFocusedControl {
    place: Cell<Option<Bounds<Pixels>>>,
}

pub trait ScrollsIntoView: InteractiveElement + ParentElement + Styled + Sized {
    fn scrolls_into_view(self) -> Self {
        let place = Rc::new(Cell::new(Bounds::default()));
        let noted_place = Rc::clone(&place);
        let note_place = canvas(
            move |bounds, _, _| noted_place.set(bounds),
            |_, (), _, _| {},
        );
        self.relative()
            .child(note_place.absolute().inset_0())
            .on_action(move |request: &RevealFocusedControl, _, cx| {
                request.place.set(Some(place.get()));
                cx.propagate();
            })
    }
}

impl<Control: InteractiveElement + ParentElement + Styled + Sized> ScrollsIntoView for Control {}

pub fn reveal_after(key: &str, window: &mut Window, cx: &mut App) {
    let focused = window
        .focused(cx)
        .filter(|_| key == KEY_THAT_MOVES_THE_FOCUS);
    if let Some(focused) = focused {
        focused.dispatch_action(&RevealFocusedControl::default(), window, cx);
    }
}

pub fn reveal_around_focus(place: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    if let Some(focused) = window.focused(cx) {
        let request = RevealFocusedControl {
            place: Cell::new(Some(place)),
        };
        focused.dispatch_action(&request, window, cx);
    }
}

impl RevealFocusedControl {
    pub fn scroll(&self, area: &ScrollHandle, window: &mut Window) {
        let Some(control) = self.place.get() else {
            return;
        };
        let viewport = area.bounds();
        let hidden_above = (viewport.top() - control.top()).max(px(0.0));
        let room_above = (control.top() - viewport.top()).max(px(0.0));
        let hidden_below = (control.bottom() - viewport.bottom()).max(px(0.0));
        let movement = hidden_above - hidden_below.min(room_above);
        if movement == px(0.0) {
            return;
        }
        let mut offset = area.offset();
        offset.y += movement;
        area.set_offset(offset);
        window.refresh();
    }
}
