use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    App, AppContext as _, Bounds, Context, Div, Entity, Focusable as _, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, Render, Role, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _,
};
use gpui_component::input::{Escape, Input, InputEvent, InputState};
use gpui_component::{ElementExt as _, Sizable as _};
use omegaterm_engine::contract::settings::{SettingChange, SettingsRequest, TerminalSettings};

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::state::Application;
use crate::window::controls::focus_outline;
use crate::window::in_window::InWindow;
use crate::window::revealing::reveal_around_focus;

use super::controls::{hint, labelled_row};

const LABEL: &str = "Lines each pane keeps";
const FIELD_WIDTH: f32 = 96.0;
const FIELD_HEIGHT: f32 = 28.0;
const FIELD_PADDING: f32 = 8.0;
const CORNER: f32 = 6.0;
const TEXT_SIZE: f32 = 13.0;
const DIGITS_IN_A_GROUP: usize = 3;
const GROUP_SEPARATOR: &str = ",";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Entry {
    Unchanged,
    Typed,
    Refused,
}

pub(super) struct SavedLinesField {
    application: Entity<Application>,
    input: Entity<InputState>,
    lines_in_use: usize,
    entry: Entry,
    known_text: SharedString,
    place: Rc<Cell<Bounds<Pixels>>>,
    _subscriptions: [Subscription; 3],
}

impl SavedLinesField {
    pub fn new(
        application: &Entity<Application>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let lines_in_use = lines_in_use(application.read(cx));
        let input =
            cx.new(|cx| InputState::new(window, cx).default_value(lines_in_use.to_string()));
        let subscriptions = [
            cx.observe_in(application, window, |field, _, window, cx| {
                field.follow_application(InWindow { window, cx });
            }),
            cx.subscribe_in(&input, window, |field, _, event, window, cx| {
                field.take_input_event(event, InWindow { window, cx });
            }),
            cx.on_release(|field, cx| field.use_typed_number(cx)),
        ];
        Self {
            application: application.clone(),
            input,
            lines_in_use,
            entry: Entry::Unchanged,
            known_text: lines_in_use.to_string().into(),
            place: Rc::default(),
            _subscriptions: subscriptions,
        }
    }

    fn follow_application(&mut self, place: InWindow<'_, '_, Self>) {
        let lines_before = self.lines_in_use;
        self.lines_in_use = lines_in_use(self.application.read(place.cx));
        let keeps_typed_text = match self.entry {
            Entry::Unchanged => false,
            Entry::Typed => true,
            Entry::Refused => self.lines_in_use == lines_before,
        };
        place.cx.notify();
        if !keeps_typed_text {
            self.show(self.lines_in_use, place);
        }
    }

    fn take_input_event(&mut self, event: &InputEvent, place: InWindow<'_, '_, Self>) {
        place.cx.notify();
        match event {
            InputEvent::Change => self.note_typed_text(place.cx),
            InputEvent::PressEnter { .. } => self.finish_typing(place),
            InputEvent::Blur if !self.has_keyboard(place.window, place.cx) => {
                self.finish_typing(place);
            }
            InputEvent::Focus => reveal_around_focus(self.place.get(), place.window, place.cx),
            InputEvent::Blur => {}
        }
    }

    fn note_typed_text(&mut self, cx: &App) {
        let text = self.input.read(cx).value();
        if text != self.known_text {
            self.known_text = text;
            self.entry = Entry::Typed;
        }
    }

    fn has_keyboard(&self, window: &Window, cx: &App) -> bool {
        self.input.focus_handle(cx).is_focused(window)
    }

    fn finish_typing(&mut self, place: InWindow<'_, '_, Self>) {
        self.use_typed_number(place.cx);
        if let Some(lines) = self.accepted_lines(place.cx) {
            self.show(lines, place);
        }
    }

    fn use_typed_number(&mut self, cx: &App) {
        if self.entry != Entry::Typed {
            return;
        }
        let Some(lines) = self.accepted_lines(cx) else {
            self.entry = Entry::Refused;
            return;
        };
        self.entry = Entry::Unchanged;
        if lines != self.lines_in_use {
            let change = SettingChange::ScrollbackLines(lines);
            self.application
                .read(cx)
                .change_settings(SettingsRequest::Change(change));
        }
    }

    fn accepted_lines(&self, cx: &App) -> Option<usize> {
        let typed = self.input.read(cx).value();
        let lines = typed.trim().parse().ok()?;
        let is_offered = TerminalSettings::OFFERED_SCROLLBACK_LINES.contains(&lines);
        let is_accepted = is_offered || lines == self.lines_in_use;
        is_accepted.then_some(lines)
    }

    fn show(&mut self, lines: usize, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        self.entry = Entry::Unchanged;
        let text = SharedString::from(lines.to_string());
        if self.known_text == text {
            return;
        }
        self.known_text = text.clone();
        self.input
            .update(cx, |input, cx| input.set_value(text, window, cx));
    }

    fn put_back(&mut self, place: InWindow<'_, '_, Self>) {
        if self.entry == Entry::Unchanged {
            return;
        }
        place.cx.stop_propagation();
        place.cx.notify();
        self.show(self.lines_in_use, place);
    }

    fn explanation(&self, colours: &WindowColours) -> Stateful<Div> {
        let is_refused = self.entry == Entry::Refused;
        let text = match is_refused {
            true => refusal(self.lines_in_use),
            false => description(),
        };
        hint(text.clone(), colours)
            .id("saved-lines-explanation")
            .role(Role::Status)
            .aria_label(text)
            .when(is_refused, |explanation| {
                explanation.text_color(colours.statuses.needs_you)
            })
    }

    fn field(&self, colours: &WindowColours, place: InWindow<'_, '_, Self>) -> Div {
        let InWindow { window, cx } = place;
        div()
            .debug_selector(|| "saved-lines".into())
            .flex_none()
            .w(sized(FIELD_WIDTH))
            .h(sized(FIELD_HEIGHT))
            .rounded(sized(CORNER))
            .border_1()
            .border_color(colours.line)
            .when(self.entry == Entry::Refused, |field| {
                field.border_color(colours.statuses.needs_you)
            })
            .when(self.has_keyboard(window, cx), |field| {
                field.shadow(focus_outline(colours))
            })
            .capture_action(cx.listener(|field, _: &Escape, window, cx| {
                field.put_back(InWindow { window, cx });
            }))
            .child(
                Input::new(&self.input)
                    .aria_label(LABEL)
                    .appearance(false)
                    .h_full()
                    .px(sized(FIELD_PADDING))
                    .small()
                    .text_size(sized(TEXT_SIZE)),
            )
    }
}

fn lines_in_use(application: &Application) -> usize {
    application.settings().terminal.scrollback_lines
}

fn description() -> String {
    let offered = offered_numbers();
    format!(
        "A whole number {offered}. With a smaller number, every pane loses its older lines at once."
    )
}

fn refusal(lines_in_use: usize) -> String {
    let offered = offered_numbers();
    let in_use = with_separators(lines_in_use);
    format!(
        "Not saved. Type a whole number {offered}, digits only. The number in use is still {in_use}."
    )
}

fn offered_numbers() -> String {
    let offered = TerminalSettings::OFFERED_SCROLLBACK_LINES;
    let fewest = with_separators(*offered.start());
    let most = with_separators(*offered.end());
    format!("from {fewest} to {most}")
}

fn with_separators(number: usize) -> String {
    let digits = number.to_string();
    let groups = digits.as_bytes().rchunks(DIGITS_IN_A_GROUP).rev();
    groups
        .map(String::from_utf8_lossy)
        .collect::<Vec<_>>()
        .join(GROUP_SEPARATOR)
}

impl Render for SavedLinesField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colours = *self.application.read(cx).appearance().colours();
        let field = self.field(&colours, InWindow { window, cx });
        let place = Rc::clone(&self.place);
        div()
            .debug_selector(|| "saved-lines-row".into())
            .on_prepaint(move |bounds, _, _| place.set(bounds))
            .child(labelled_row(LABEL, field))
            .child(self.explanation(&colours))
    }
}
