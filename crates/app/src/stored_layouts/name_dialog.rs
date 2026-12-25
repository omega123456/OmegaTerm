use gpui::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div,
};
use gpui_component::WindowExt as _;
use gpui_component::input::{InputEvent, InputState};

use crate::app_zoom::sized;
use crate::application::state::Application;
use crate::application::stored_layouts::name_taken_note;
use crate::window::controls::{main_button, text_button};
use crate::window::field_dialog::{FieldDialog, FieldDialogBody, show_field_dialog};
use crate::window::framed_dialog::{DIALOG_BUTTON_HEIGHT, FramedDialog};
use crate::window::in_window::InWindow;

use super::renaming::name_input;

const TITLE: &str = "Save layout";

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
            field,
            name_to_replace: None,
        });
        show_field_dialog(&view, window, cx);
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

impl FieldDialog for NameDialog {
    fn field(&self) -> &Entity<InputState> {
        &self.field
    }
}

impl FramedDialog for NameDialog {
    fn title(&self, _cx: &App) -> SharedString {
        TITLE.into()
    }

    fn application(&self) -> &Entity<Application> {
        &self.application
    }

    fn when_cancelled(application: &Entity<Application>, cx: &mut App) {
        application.update(cx, Application::stop_naming_layout);
    }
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
            .min_h(sized(DIALOG_BUTTON_HEIGHT))
            .on_click(cx.listener(|dialog, _, window, cx| {
                dialog.cancel(InWindow { window, cx });
            }));
        let save = main_button("save-name", label, &colours)
            .min_h(sized(DIALOG_BUTTON_HEIGHT))
            .on_click(cx.listener(|dialog, _, window, cx| {
                dialog.save(InWindow { window, cx });
            }));
        FieldDialogBody {
            label: "Name",
            field: name_input(&self.field, &colours),
            note: warning,
            buttons: vec![cancel.into_any_element(), save.into_any_element()],
        }
        .drawn()
    }
}
