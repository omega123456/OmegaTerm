pub mod enhanced;
pub mod option_key;
pub mod usual;
pub mod windows_events;

use alacritty_terminal::term::TermMode;

use crate::contract::input::{Key, KeyAction, KeyPress, Modifiers, NamedKey};
use crate::contract::shells::Platform;

const ADD_LINE_IN_FISH: &[u8] = b"\x1b\r";

#[derive(Clone, Copy, Debug)]
pub struct KeyEncoding {
    pub modes: TermMode,
    pub platform: Platform,
    pub option_acts_as_alt: bool,
}

impl KeyEncoding {
    pub fn encode(self, press: &KeyPress) -> Option<Vec<u8>> {
        match self.platform {
            Platform::Mac => self.encode_on_mac(press),
            Platform::Windows => encode_on_windows(press, self.modes),
        }
    }

    pub fn encode_for_fish(self, press: &KeyPress) -> Option<Vec<u8>> {
        if press.action != KeyAction::Release && adds_line(press) {
            return Some(ADD_LINE_IN_FISH.into());
        }
        encode_usual(&self.without_option_characters(press), TermMode::empty())
    }

    fn encode_on_mac(self, press: &KeyPress) -> Option<Vec<u8>> {
        let press = self.without_option_characters(press);
        if self.modes.intersects(TermMode::KITTY_KEYBOARD_PROTOCOL) {
            return enhanced::encode(&press, self.modes);
        }
        encode_usual(&press, self.modes)
    }

    fn without_option_characters(self, press: &KeyPress) -> KeyPress {
        let is_option_key = self.platform == Platform::Mac && press.modifiers.alt;
        let is_option_as_alt = is_option_key && self.option_acts_as_alt;
        let has_other_modifier = press.modifiers.control || press.modifiers.command;
        let mut press = press.clone();
        if is_option_as_alt && !has_other_modifier {
            press.produced_text = None;
        }
        press
    }
}

fn encode_on_windows(press: &KeyPress, modes: TermMode) -> Option<Vec<u8>> {
    let has_usual_code = typed_text(press).is_some() || !windows_events::is_needed_for(press);
    if has_usual_code {
        return encode_usual(press, modes);
    }
    if modes.intersects(TermMode::KITTY_KEYBOARD_PROTOCOL) {
        return enhanced::encode(press, modes);
    }
    Some(windows_events::encode(press))
}

fn encode_usual(press: &KeyPress, modes: TermMode) -> Option<Vec<u8>> {
    if press.action == KeyAction::Release {
        return None;
    }
    if let Some(text) = typed_text(press) {
        return Some(text.into());
    }
    usual::encode(press, modes.contains(TermMode::APP_CURSOR))
}

fn adds_line(press: &KeyPress) -> bool {
    let has_line_modifier = press.modifiers.shift || press.modifiers.alt;
    press.key == Key::Named(NamedKey::Enter) && has_line_modifier
}

pub fn typed_text(press: &KeyPress) -> Option<&str> {
    let is_named_key = matches!(press.key, Key::Named(_) | Key::Function(_));
    press
        .produced_text
        .as_deref()
        .filter(|text| !text.is_empty() && !is_named_key && !text.chars().any(char::is_control))
}

pub fn is_interrupt(press: &KeyPress) -> bool {
    let is_escape = press.key == Key::Named(NamedKey::Escape);
    is_escape || is_control_c(press)
}

pub fn is_control_c(press: &KeyPress) -> bool {
    let only_control = Modifiers {
        control: true,
        ..Modifiers::default()
    };
    let is_letter_c = matches!(press.key, Key::Character('c' | 'C'));
    is_letter_c && press.modifiers == only_control
}
