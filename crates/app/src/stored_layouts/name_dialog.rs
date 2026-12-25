use gpui::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Subscription, Window,
    div,
};
use gpui_component::WindowExt as _;
use gpui_component::dialog::Dialog;
use gpui_component::input::{InputEvent, InputState};

use crate::app_zoom::{drawn_length, sized};
use crate::application::state::Application;
use crate::application::stored_layouts::name_taken_note;
use crate::window::controls::{main_button, text_button};
use crate::window::dialogs::{DIALOG_WIDTH, looks_like_a_question};
use crate::window::in_window::InWindow;

use super::renaming::name_input;

const TITLE: &str = "Save layout";
const GAP: f32 = 12.0;
const SMALL_GAP: f32 = 4.0;
const BUTTON_GAP: f32 = 8.0;
const BUTTON_HEIGHT: f32 = 32.0;

pub struct NameDialog {
    application: Entity<Application>,
    field: Entity<InputState>,
    name_to_replace: Option<String>,
    _events: Subscription,
}

impl NameDialog {
    pub fn show(application: &Entity<Application>, window: &mut Window, cx: &mut App) {
        let Some(wanted) = application.read(cx).layout_to_name().cloned() else {
            return;
        };
        let field = cx.new(|cx| InputState::new(window, cx).default_value(wanted.suggested_name));
        let view = cx.new(|cx| Self {
            application: application.clone(),
            _events: cx.subscribe_in(&field, window, |dialog: &mut Self, _, event, window, cx| {
                dialog.take_input_event(event, InWindow { window, cx });
            }),
            field: field.clone(),
            name_to_replace: None,
        });
        window.open_dialog(cx, move |dialog, window, cx| {
            Self::frame(&view, dialog, InDialog { window, cx })
        });
        field.update(cx, |field, cx| {
            field.focus(window, cx);
            field.select_all(window, cx);
        });
    }

    fn frame(view: &Entity<Self>, dialog: Dialog, place: InDialog<'_>) -> Dialog {
        let InDialog { window, cx } = place;
        let application = view.read(cx).application.clone();
        let colours = *application.read(cx).appearance().colours();
        let width = drawn_length(DIALOG_WIDTH, window).min(window.viewport_size().width);
        looks_like_a_question(dialog, &colours)
            .title(TITLE)
            .width(width)
            .close_button(false)
            .overlay_closable(false)
            .centered()
            .on_ok(|_, _, _| false)
            .on_cancel(move |_, _, cx| {
                application.update(cx, Application::stop_naming_layout);
                true
            })
            .child(view.clone())
    }

    fn take_input_event(&mut self, event: &InputEvent, place: InWindow<'_, '_, Self>) {
        match event {
            InputEvent::PressEnter { .. } => self.save(place),
            InputEvent::Change => self.forget_other_name(place.cx),
            InputEvent::Focus | InputEvent::Blur => {}
        }
    }

    fn typed_name(&self, cx: &App) -> String {
        self.field.read(cx).value().trim().to_owned()
    }

    fn forget_other_name(&mut self, cx: &mut Context<Self>) {
        if self.name_to_replace != Some(self.typed_name(cx)) {
            self.name_to_replace = None;
            cx.notify();
        }
    }

    fn save(&mut self, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        let name = self.typed_name(cx);
        let application = self.application.read(cx);
        let is_taken = application.stored_layouts().layout_called(&name).is_some();
        let is_agreed = self.name_to_replace.as_ref() == Some(&name);
        if is_taken && !is_agreed {
            self.name_to_replace = Some(name);
            cx.notify();
            return;
        }
        window.close_dialog(cx);
        self.application
            .update(cx, |application, cx| application.save_layout_as(&name, cx));
    }

    fn cancel(&self, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        window.close_dialog(cx);
        self.application.update(cx, Application::stop_naming_layout);
    }
}

struct InDialog<'dialog> {
    window: &'dialog Window,
    cx: &'dialog App,
}

impl Render for NameDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colours = *self.application.read(cx).appearance().colours();
        let layouts = self.application.read(cx).stored_layouts();
        let replaced = self
            .name_to_replace
            .as_ref()
            .and_then(|name| layouts.layout_called(name));
        let label = match replaced {
            Some(_) => "Replace",
            None => "Save",
        };
        let warning = replaced.map(|layout| {
            div()
                .debug_selector(|| "name-is-taken".into())
                .text_color(colours.statuses.needs_you)
                .child(format!(
                    "{} Saving replaces it.",
                    name_taken_note(&layout.name)
                ))
        });
        let cancel = text_button("Cancel", "Cancel", &colours)
            .min_h(sized(BUTTON_HEIGHT))
            .on_click(cx.listener(|dialog, _, window, cx| {
                dialog.cancel(InWindow { window, cx });
            }));
        let save = main_button("save-name", label, &colours)
            .min_h(sized(BUTTON_HEIGHT))
            .on_click(cx.listener(|dialog, _, window, cx| {
                dialog.save(InWindow { window, cx });
            }));
        div()
            .flex()
            .flex_col()
            .gap(sized(GAP))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(sized(SMALL_GAP))
                    .child("Name")
                    .child(name_input(&self.field, &colours)),
            )
            .children(warning)
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(sized(BUTTON_GAP))
                    .child(cancel)
                    .child(save),
            )
    }
}
