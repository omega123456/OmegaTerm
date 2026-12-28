use gpui::{AnyElement, App, Div, Entity, ParentElement as _, Styled as _, Window, div};
use gpui_component::input::InputState;

use crate::app_zoom::sized;

use super::framed_dialog::{FramedDialog, show_framed_dialog};
use super::held_enter::HearsReleasedEnter as _;

const GAP: f32 = 12.0;
const LABEL_GAP: f32 = 4.0;
const BUTTON_GAP: f32 = 8.0;

pub trait FieldDialog: FramedDialog {
    fn field(&self) -> &Entity<InputState>;
}

pub fn show_field_dialog<View: FieldDialog>(
    view: &Entity<View>,
    window: &mut Window,
    cx: &mut App,
) {
    let field = view.read(cx).field().clone();
    show_framed_dialog(view, window, cx);
    field.update(cx, |field, cx| {
        field.focus(window, cx);
        field.select_all(window, cx);
    });
}

pub struct FieldDialogBody {
    pub label: &'static str,
    pub field: Div,
    pub note: Option<Div>,
    pub buttons: Vec<AnyElement>,
}

impl FieldDialogBody {
    pub fn drawn(self) -> Div {
        let labelled_field = div()
            .flex()
            .flex_col()
            .gap(sized(LABEL_GAP))
            .child(self.label)
            .child(self.field);
        let buttons = div()
            .flex()
            .justify_end()
            .gap(sized(BUTTON_GAP))
            .children(self.buttons);
        div()
            .hears_released_enter()
            .flex()
            .flex_col()
            .gap(sized(GAP))
            .child(labelled_field)
            .children(self.note)
            .child(buttons)
    }
}
