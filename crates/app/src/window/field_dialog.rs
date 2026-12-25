use gpui::{App, Div, Entity, ParentElement as _, Render, SharedString, Styled as _, Window, div};
use gpui_component::WindowExt as _;
use gpui_component::dialog::Dialog;
use gpui_component::input::InputState;

use crate::app_zoom::{drawn_length, sized};
use crate::application::state::Application;

use super::dialogs::{DIALOG_WIDTH, looks_like_a_question};

pub const DIALOG_BUTTON_HEIGHT: f32 = 32.0;
const GAP: f32 = 12.0;
const LABEL_GAP: f32 = 4.0;
const BUTTON_GAP: f32 = 8.0;

pub trait FieldDialog: Render + Sized {
    fn title(&self, cx: &App) -> SharedString;
    fn application(&self) -> &Entity<Application>;
    fn field(&self) -> &Entity<InputState>;
    fn when_cancelled(application: &Entity<Application>, cx: &mut App);
}

pub fn show_field_dialog<View: FieldDialog>(
    view: &Entity<View>,
    window: &mut Window,
    cx: &mut App,
) {
    let field = view.read(cx).field().clone();
    let shown = view.clone();
    window.open_dialog(cx, move |dialog, window, cx| {
        framed(&shown, dialog, InDialog { window, cx })
    });
    field.update(cx, |field, cx| {
        field.focus(window, cx);
        field.select_all(window, cx);
    });
}

struct InDialog<'dialog> {
    window: &'dialog Window,
    cx: &'dialog App,
}

fn framed<View: FieldDialog>(view: &Entity<View>, dialog: Dialog, place: InDialog<'_>) -> Dialog {
    let InDialog { window, cx } = place;
    let application = view.read(cx).application().clone();
    let colours = *application.read(cx).appearance().colours();
    let width = drawn_length(DIALOG_WIDTH, window).min(window.viewport_size().width);
    looks_like_a_question(dialog, &colours)
        .title(view.read(cx).title(cx))
        .width(width)
        .close_button(false)
        .overlay_closable(false)
        .centered()
        .on_ok(|_, _, _| false)
        .on_cancel(move |_, _, cx| {
            View::when_cancelled(&application, cx);
            true
        })
        .child(view.clone())
}

pub struct FieldDialogBody {
    pub label: &'static str,
    pub field: Div,
    pub note: Option<Div>,
    pub buttons: Vec<gpui::AnyElement>,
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
            .flex()
            .flex_col()
            .gap(sized(GAP))
            .child(labelled_field)
            .children(self.note)
            .child(buttons)
    }
}
