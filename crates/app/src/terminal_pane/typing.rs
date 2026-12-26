use gpui::{Context, KeyDownEvent, KeyUpEvent};
use omegaterm_engine::contract::input::{KeyAction, KeyPress, KeyboardLayout, Modifiers};
use omegaterm_engine::contract::requests::PaneRequest;
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::terminal::keys::{is_control_c, option_key};

use super::composition::Composition;
use super::keys;
use super::messages::PaneMessage;
use super::pane::TerminalPane;

#[derive(Default)]
pub struct TypingState {
    pub composition: Option<Composition>,
    key_waiting_for_text: Option<KeyPress>,
}

impl TypingState {
    fn take_key_for(&mut self, text: &str) -> Option<KeyPress> {
        self.key_waiting_for_text
            .take()
            .filter(|press| press.produced_text.as_deref() == Some(text))
    }
}

impl TerminalPane {
    pub(super) fn press_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let press = keys::key_press(&event.keystroke, action_of(event));
        let Some(press) = press.filter(|press| !press.modifiers.command) else {
            return;
        };
        cx.emit(PaneMessage::PersonTyped);
        if self.copies_instead(&press) {
            cx.stop_propagation();
            self.copy();
            self.clear_selection();
            return;
        }
        if types_text(event, option_acts_as_alt(self, cx)) {
            self.typing.key_waiting_for_text = Some(press);
            return;
        }
        cx.stop_propagation();
        self.send(PaneRequest::PressKey(press));
    }

    pub(super) fn release_key(&self, event: &KeyUpEvent) {
        let release = keys::key_press(&event.keystroke, KeyAction::Release);
        if let Some(release) = release.filter(|press| !press.modifiers.command) {
            self.send(PaneRequest::PressKey(release));
        }
    }

    fn copies_instead(&self, press: &KeyPress) -> bool {
        let is_allowed = self.look.settings.mouse.ctrl_c_copies;
        let is_on_windows = Platform::current() == Platform::Windows;
        is_on_windows && is_allowed && is_control_c(press) && self.has_selection()
    }

    pub(super) fn type_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.typing.composition = None;
        let request = self
            .typing
            .take_key_for(text)
            .map_or_else(|| PaneRequest::TypeText(text.into()), PaneRequest::PressKey);
        self.send(request);
        cx.notify();
    }

    pub(super) fn compose(&mut self, composition: Option<Composition>, cx: &mut Context<Self>) {
        self.typing.key_waiting_for_text = None;
        self.typing.composition = composition;
        cx.notify();
    }
}

const fn action_of(event: &KeyDownEvent) -> KeyAction {
    if event.is_held {
        return KeyAction::Repeat;
    }
    KeyAction::Press
}

fn types_text(event: &KeyDownEvent, option_acts_as_alt: bool) -> bool {
    let has_text = keys::produced_text(&event.keystroke).is_some();
    if !has_text || event.prefer_character_input {
        return has_text;
    }
    let pressed = keys::modifiers(event.keystroke.modifiers);
    let types_option_characters = Platform::current() == Platform::Mac && !option_acts_as_alt;
    let without_typing_modifiers = Modifiers {
        shift: false,
        alt: pressed.alt && !types_option_characters,
        ..pressed
    };
    without_typing_modifiers == Modifiers::default()
}

fn option_acts_as_alt(pane: &TerminalPane, cx: &Context<TerminalPane>) -> bool {
    let layout = KeyboardLayout {
        system_name: cx.keyboard_layout().id().into(),
    };
    option_key::acts_as_alt(pane.look.settings.terminal.option_key, Some(&layout))
}
