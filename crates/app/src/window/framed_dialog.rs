use gpui::{
    AnyElement, App, Entity, ParentElement as _, Render, SharedString, Window,
    prelude::FluentBuilder as _,
};
use gpui_component::WindowExt as _;
use gpui_component::dialog::Dialog;

use crate::app_zoom::drawn_length;
use crate::application::state::Application;

use super::dialogs::{DIALOG_WIDTH, looks_like_a_question};

pub const DIALOG_BUTTON_HEIGHT: f32 = 32.0;

pub trait FramedDialog: Render + Sized {
    fn title(&self, cx: &App) -> SharedString;
    fn application(&self) -> &Entity<Application>;
    fn when_cancelled(application: &Entity<Application>, cx: &mut App);

    fn footer(_view: &Entity<Self>, _cx: &App) -> Option<AnyElement> {
        None
    }
}

pub fn show_framed_dialog<View: FramedDialog>(
    view: &Entity<View>,
    window: &mut Window,
    cx: &mut App,
) {
    let shown = view.clone();
    window.open_dialog(cx, move |dialog, window, cx| {
        framed(&shown, dialog, InDialog { window, cx })
    });
}

struct InDialog<'dialog> {
    window: &'dialog Window,
    cx: &'dialog App,
}

fn framed<View: FramedDialog>(view: &Entity<View>, dialog: Dialog, place: InDialog<'_>) -> Dialog {
    let InDialog { window, cx } = place;
    let application = view.read(cx).application().clone();
    let colours = *application.read(cx).appearance().colours();
    let width = drawn_length(DIALOG_WIDTH, window).min(window.viewport_size().width);
    let footer = View::footer(view, cx);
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
        .when_some(footer, Dialog::footer)
        .child(view.clone())
}
