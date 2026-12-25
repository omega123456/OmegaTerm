use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    App, AppContext as _, Bounds, Context, Entity, FocusHandle, Focusable, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, Render, SharedString, Styled as _, Subscription,
    Window, div, prelude::FluentBuilder as _,
};
use gpui_component::Sizable as _;
use gpui_component::input::{Escape, Input, InputEvent, InputState};

use crate::app_zoom::sized;
use crate::application::settings_view::PanelChange;
use crate::application::state::Application;
use crate::window::controls::focus_outline;
use crate::window::in_window::InWindow;
use crate::window::revealing::reveal_around_focus;

const FIELD_HEIGHT: f32 = 28.0;
const FIELD_PADDING: f32 = 8.0;
const CORNER: f32 = 6.0;
const TEXT_SIZE: f32 = 13.0;

pub(super) trait TypedSetting: Clone + PartialEq + 'static {
    type Value: Clone + PartialEq + 'static;

    fn look(&self) -> TypedFieldLook;
    fn text_of(&self, value: Self::Value) -> String;
    fn read(&self, typed: &str) -> Option<Self::Value>;
    fn change_to(&self, value: Self::Value, application: &Application) -> PanelChange;
}

pub(super) struct TypedFieldLook {
    pub label: SharedString,
    pub selector: SharedString,
    pub width: f32,
}

#[derive(Clone, PartialEq)]
pub(super) struct InUse<Setting: TypedSetting> {
    pub setting: Setting,
    pub value: Setting::Value,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Entry {
    Unchanged,
    Typed,
    Refused,
}

pub(super) struct TypedField<Setting: TypedSetting> {
    application: Entity<Application>,
    input: Entity<InputState>,
    in_use: InUse<Setting>,
    entry: Entry,
    known_text: SharedString,
    is_usable: bool,
    place: Rc<Cell<Bounds<Pixels>>>,
    _subscriptions: [Subscription; 2],
}

impl<Setting: TypedSetting> InUse<Setting> {
    fn text(&self) -> SharedString {
        self.setting.text_of(self.value.clone()).into()
    }
}

impl<Setting: TypedSetting> Focusable for TypedField<Setting> {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl<Setting: TypedSetting> TypedField<Setting> {
    pub fn new<Page: 'static>(
        in_use: InUse<Setting>,
        application: &Entity<Application>,
        place: &mut InWindow<'_, '_, Page>,
    ) -> Entity<Self> {
        let InWindow { window, cx } = place;
        let application = application.clone();
        cx.new(|cx| Self::showing(in_use, application, InWindow { window, cx }))
    }

    fn showing(
        in_use: InUse<Setting>,
        application: Entity<Application>,
        place: InWindow<'_, '_, Self>,
    ) -> Self {
        let InWindow { window, cx } = place;
        let text = in_use.text();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(text.clone()));
        let subscriptions = [
            cx.subscribe_in(&input, window, |field, _, event, window, cx| {
                field.take_input_event(event, InWindow { window, cx });
            }),
            cx.on_release(Self::use_typed_text),
        ];
        Self {
            application,
            input,
            in_use,
            entry: Entry::Unchanged,
            known_text: text,
            is_usable: true,
            place: Rc::default(),
            _subscriptions: subscriptions,
        }
    }

    pub const fn in_use(&self) -> &InUse<Setting> {
        &self.in_use
    }

    pub fn is_refused(&self) -> bool {
        self.entry == Entry::Refused
    }

    pub fn notes_place(&self) -> impl Fn(Bounds<Pixels>, &mut Window, &mut App) + 'static {
        let place = Rc::clone(&self.place);
        move |bounds, _, _| place.set(bounds)
    }

    pub fn follow<Page: 'static>(
        entity: &Entity<Self>,
        in_use: InUse<Setting>,
        place: &mut InWindow<'_, '_, Page>,
    ) {
        let InWindow { window, cx } = place;
        entity.update(*cx, |field, cx| {
            field.use_new(in_use, InWindow { window, cx })
        });
    }

    pub fn switch(entity: &Entity<Self>, is_usable: bool, cx: &mut App) {
        entity.update(cx, |field, cx| {
            field.is_usable = is_usable;
            cx.notify();
        });
    }

    fn use_new(&mut self, in_use: InUse<Setting>, place: InWindow<'_, '_, Self>) {
        let is_same = self.in_use == in_use;
        self.in_use = in_use;
        let keeps_typed_text = match self.entry {
            Entry::Unchanged => false,
            Entry::Typed => true,
            Entry::Refused => is_same,
        };
        if !is_same {
            place.cx.notify();
        }
        if !keeps_typed_text {
            self.show_in_use(place);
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
        self.use_typed_text(place.cx);
        if let Some(value) = self.accepted_value(place.cx) {
            let text = self.in_use.setting.text_of(value);
            self.show(text.into(), place);
        }
    }

    fn use_typed_text(&mut self, cx: &mut App) {
        if self.entry != Entry::Typed {
            return;
        }
        let Some(value) = self.accepted_value(cx) else {
            self.entry = Entry::Refused;
            return;
        };
        self.entry = Entry::Unchanged;
        if value == self.in_use.value {
            return;
        }
        let change = self
            .in_use
            .setting
            .change_to(value, self.application.read(cx));
        self.application
            .update(cx, |application, cx| application.make_change(change, cx));
    }

    fn accepted_value(&self, cx: &App) -> Option<Setting::Value> {
        let typed = self.input.read(cx).value();
        let typed = typed.trim();
        if *typed == *self.in_use.text() {
            return Some(self.in_use.value.clone());
        }
        self.in_use.setting.read(typed)
    }

    fn show_in_use(&mut self, place: InWindow<'_, '_, Self>) {
        self.show(self.in_use.text(), place);
    }

    fn show(&mut self, text: SharedString, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        self.entry = Entry::Unchanged;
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
        self.show_in_use(place);
    }
}

impl<Setting: TypedSetting> Render for TypedField<Setting> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colours = *self.application.read(cx).appearance().colours();
        let TypedFieldLook {
            label,
            selector,
            width,
        } = self.in_use.setting.look();
        div()
            .debug_selector(move || selector.into())
            .flex_none()
            .w(sized(width))
            .h(sized(FIELD_HEIGHT))
            .rounded(sized(CORNER))
            .border_1()
            .border_color(colours.line)
            .when(self.is_refused(), |field| {
                field.border_color(colours.statuses.needs_you)
            })
            .when(self.has_keyboard(window, cx), |field| {
                field.shadow(focus_outline(&colours))
            })
            .capture_action(cx.listener(|field, _: &Escape, window, cx| {
                field.put_back(InWindow { window, cx });
            }))
            .child(
                Input::new(&self.input)
                    .disabled(!self.is_usable)
                    .aria_label(label)
                    .appearance(false)
                    .h_full()
                    .px(sized(FIELD_PADDING))
                    .small()
                    .text_size(sized(TEXT_SIZE)),
            )
    }
}
