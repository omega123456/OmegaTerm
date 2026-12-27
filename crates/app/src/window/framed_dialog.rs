use gpui::{
    AnyElement, App, Entity, ParentElement as _, Render, SharedString, Styled as _, Window,
    prelude::FluentBuilder as _,
};
use gpui_component::WindowExt as _;
use gpui_component::dialog::Dialog;

use crate::app_zoom::{drawn_length, sized};
use crate::application::state::Application;

use super::dialogs::{DIALOG_WIDTH, looks_like_a_question};

pub const DIALOG_BUTTON_HEIGHT: f32 = 32.0;
const OWN_FRAME_CORNER: f32 = 12.0;

pub trait FramedDialog: Render + Sized {
    fn title(&self, cx: &App) -> SharedString;
    fn application(&self) -> &Entity<Application>;
    fn when_cancelled(application: &Entity<Application>, cx: &mut App);

    fn width(&self) -> f32 {
        DIALOG_WIDTH
    }

    fn draws_own_frame(&self) -> bool {
        false
    }

    fn keep_open_on_cancel(_view: &Entity<Self>, _window: &mut Window, _cx: &mut App) -> bool {
        false
    }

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
    let framed_view = view.read(cx);
    let application = framed_view.application().clone();
    let colours = *application.read(cx).appearance().colours();
    let width = drawn_length(framed_view.width(), window).min(window.viewport_size().width);
    let dialog = looks_like_a_question(dialog, &colours);
    let dialog = match framed_view.draws_own_frame() {
        true => dialog
            .p_0()
            .gap_0()
            .rounded(sized(OWN_FRAME_CORNER))
            .overflow_hidden(),
        false => dialog.title(framed_view.title(cx)),
    };
    let footer = View::footer(view, cx);
    let cancel_view = view.clone();
    dialog
        .width(width)
        .close_button(false)
        .overlay_closable(false)
        .centered()
        .on_ok(|_, _, _| false)
        .on_cancel(move |_, window, cx| {
            if View::keep_open_on_cancel(&cancel_view, window, cx) {
                return false;
            }
            View::when_cancelled(&application, cx);
            true
        })
        .when_some(footer, Dialog::footer)
        .child(view.clone())
}
