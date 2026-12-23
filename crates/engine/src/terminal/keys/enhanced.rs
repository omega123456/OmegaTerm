use alacritty_terminal::term::TermMode;

use super::typed_text;
use super::usual::{self, KeySequence, function_key, modifier_code, named_sequence};
use crate::contract::input::{Key, KeyAction, KeyPress, Modifiers, NamedKey};

const NO_MODIFIERS_CODE: u8 = 1;
const ENTER_CODE: u32 = 13;
const TAB_CODE: u32 = 9;
const BACKSPACE_CODE: u32 = 127;
const ESCAPE_CODE: u32 = 27;
const SPACE_CODE: u32 = 32;
const F3_NUMBER: u8 = 3;
const F3_SEQUENCE: KeySequence = KeySequence::Number(13);

pub fn encode(press: &KeyPress, modes: TermMode) -> Option<Vec<u8>> {
    let encoder = Encoder { press, modes };
    if !encoder.is_reported() {
        return None;
    }
    if encoder.is_plain_text() {
        return typed_text(press).map(|text| text.as_bytes().to_vec());
    }
    if encoder.keeps_usual_code() {
        return usual::encode(press, false);
    }
    encoder.sequence()
}

struct Encoder<'press> {
    press: &'press KeyPress,
    modes: TermMode,
}

impl Encoder<'_> {
    fn is_reported(&self) -> bool {
        if self.press.action != KeyAction::Release {
            return true;
        }
        let uses_escape_sequence = !self.is_plain_text() && !self.keeps_usual_code();
        self.modes.contains(TermMode::REPORT_EVENT_TYPES) && uses_escape_sequence
    }

    fn reports_every_key(&self) -> bool {
        self.modes.contains(TermMode::REPORT_ALL_KEYS_AS_ESC)
    }

    fn is_plain_text(&self) -> bool {
        typed_text(self.press).is_some() && !self.reports_every_key()
    }

    fn keeps_usual_code(&self) -> bool {
        let is_typing_key = matches!(
            self.press.key,
            Key::Named(NamedKey::Enter | NamedKey::Tab | NamedKey::Backspace | NamedKey::Space)
        );
        let is_plain = self.press.modifiers == Modifiers::default();
        let is_usual_key = is_typing_key && is_plain;
        (is_usual_key || self.is_shifted_space()) && !self.reports_every_key()
    }

    fn is_shifted_space(&self) -> bool {
        let only_shift = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        self.press.key == Key::Named(NamedKey::Space) && self.press.modifiers == only_shift
    }

    fn sequence(&self) -> Option<Vec<u8>> {
        let text = match self.key_sequence() {
            Some(KeySequence::Number(number)) => format!("\x1b[{number}{}~", self.details()),
            Some(KeySequence::Letter(letter) | KeySequence::ShortLetter(letter)) => {
                self.letter_sequence(letter)
            }
            None => self.character_sequence()?,
        };
        Some(text.into_bytes())
    }

    fn key_sequence(&self) -> Option<KeySequence> {
        match self.press.key {
            Key::Named(key) => named_sequence(key),
            Key::Function(F3_NUMBER) => Some(F3_SEQUENCE),
            Key::Function(number) => function_key(number),
            Key::Character(_) => None,
        }
    }

    fn letter_sequence(&self, letter: char) -> String {
        let details = self.details();
        if details.is_empty() {
            return format!("\x1b[{letter}");
        }
        format!("\x1b[1{details}{letter}")
    }

    fn character_sequence(&self) -> Option<String> {
        let code = self.key_code()?;
        let shifted = self.shifted_key(code);
        let text = self.reported_text();
        let mut details = self.details();
        let has_text_without_details = details.is_empty() && !text.is_empty();
        if has_text_without_details {
            details.push(';');
        }
        Some(format!("\x1b[{code}{shifted}{details}{text}u"))
    }

    fn key_code(&self) -> Option<u32> {
        match self.press.key {
            Key::Character(character) => character.to_lowercase().next().map(u32::from),
            Key::Named(NamedKey::Enter) => Some(ENTER_CODE),
            Key::Named(NamedKey::Tab) => Some(TAB_CODE),
            Key::Named(NamedKey::Backspace) => Some(BACKSPACE_CODE),
            Key::Named(NamedKey::Escape) => Some(ESCAPE_CODE),
            Key::Named(NamedKey::Space) => Some(SPACE_CODE),
            Key::Named(_) | Key::Function(_) => None,
        }
    }

    fn shifted_key(&self, code: u32) -> String {
        let is_reported =
            self.modes.contains(TermMode::REPORT_ALTERNATE_KEYS) && self.press.modifiers.shift;
        let typed = typed_text(self.press).and_then(|text| text.chars().next());
        typed
            .map(u32::from)
            .filter(|shifted| is_reported && *shifted != code)
            .map(|shifted| format!(":{shifted}"))
            .unwrap_or_default()
    }

    fn reported_text(&self) -> String {
        let is_reported = self.modes.contains(TermMode::REPORT_ASSOCIATED_TEXT)
            && self.reports_every_key()
            && self.press.action != KeyAction::Release;
        let Some(text) = typed_text(self.press).filter(|_| is_reported) else {
            return String::new();
        };
        let codes: Vec<String> = text
            .chars()
            .map(|character| u32::from(character).to_string())
            .collect();
        format!(";{}", codes.join(":"))
    }

    fn details(&self) -> String {
        let modifiers = modifier_code(self.press.modifiers);
        let action = self.action_code();
        if action.is_empty() && modifiers == NO_MODIFIERS_CODE {
            return String::new();
        }
        format!(";{modifiers}{action}")
    }

    fn action_code(&self) -> &'static str {
        if !self.modes.contains(TermMode::REPORT_EVENT_TYPES) {
            return "";
        }
        match self.press.action {
            KeyAction::Press => "",
            KeyAction::Repeat => ":2",
            KeyAction::Release => ":3",
        }
    }
}
