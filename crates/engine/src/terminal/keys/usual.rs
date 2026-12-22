use crate::contract::input::{Key, KeyPress, Modifiers, NamedKey};

const ESCAPE: u8 = 0x1b;
const DELETE_BACKWARD: u8 = 0x7f;
const DELETE_WORD_BACKWARD: u8 = 0x17;
const NO_CHARACTER: u8 = 0;
const UNIT_SEPARATOR: u8 = 0x1f;
const CONTROL_MASK: u8 = 0x1f;
const NO_MODIFIERS_CODE: u8 = 1;
const SHIFT_CODE: u8 = 1;
const ALT_CODE: u8 = 2;
const CONTROL_CODE: u8 = 4;
const COMMAND_CODE: u8 = 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeySequence {
    Letter(char),
    ShortLetter(char),
    Number(u8),
}

pub fn encode(press: &KeyPress, has_application_cursor: bool) -> Option<Vec<u8>> {
    if press.modifiers.command {
        return None;
    }
    match press.key {
        Key::Character(character) => encode_character(character, press.modifiers),
        Key::Named(key) => encode_named(key, press.modifiers, has_application_cursor),
        Key::Function(number) => {
            function_key(number).map(|sequence| encode_sequence(sequence, press.modifiers))
        }
    }
}

fn encode_character(character: char, modifiers: Modifiers) -> Option<Vec<u8>> {
    if modifiers.control {
        let control = control_character(character)?;
        return Some(with_alt(&[control], modifiers));
    }
    Some(with_alt(character.to_string().as_bytes(), modifiers))
}

fn control_character(character: char) -> Option<u8> {
    match character {
        '@'..='~' => u8::try_from(character)
            .ok()
            .map(|letter| letter & CONTROL_MASK),
        ' ' | '2' => Some(NO_CHARACTER),
        '3' => Some(ESCAPE),
        '4' => Some(0x1c),
        '5' => Some(0x1d),
        '6' => Some(0x1e),
        '7' | '/' | '-' => Some(UNIT_SEPARATOR),
        '8' => Some(DELETE_BACKWARD),
        _ => None,
    }
}

fn encode_named(
    key: NamedKey,
    modifiers: Modifiers,
    has_application_cursor: bool,
) -> Option<Vec<u8>> {
    if let Some(sequence) = named_sequence(key) {
        let is_plain = modifiers == Modifiers::default();
        return Some(match sequence {
            KeySequence::Letter(letter) if is_plain && has_application_cursor => {
                format!("\x1bO{letter}").into_bytes()
            }
            _ => encode_sequence(sequence, modifiers),
        });
    }
    match key {
        NamedKey::Enter => Some(with_alt(b"\r", modifiers)),
        NamedKey::Tab if modifiers.shift => Some(b"\x1b[Z".to_vec()),
        NamedKey::Tab => Some(with_alt(b"\t", modifiers)),
        NamedKey::Space if modifiers.control => Some(with_alt(&[NO_CHARACTER], modifiers)),
        NamedKey::Space => Some(with_alt(b" ", modifiers)),
        NamedKey::Escape => Some(with_alt(&[ESCAPE], modifiers)),
        NamedKey::Backspace if modifiers.control => Some(vec![DELETE_WORD_BACKWARD]),
        NamedKey::Backspace => Some(with_alt(&[DELETE_BACKWARD], modifiers)),
        _ => None,
    }
}

pub const fn named_sequence(key: NamedKey) -> Option<KeySequence> {
    match key {
        NamedKey::Up => Some(KeySequence::Letter('A')),
        NamedKey::Down => Some(KeySequence::Letter('B')),
        NamedKey::Right => Some(KeySequence::Letter('C')),
        NamedKey::Left => Some(KeySequence::Letter('D')),
        NamedKey::Home => Some(KeySequence::Letter('H')),
        NamedKey::End => Some(KeySequence::Letter('F')),
        NamedKey::Insert => Some(KeySequence::Number(2)),
        NamedKey::Delete => Some(KeySequence::Number(3)),
        NamedKey::PageUp => Some(KeySequence::Number(5)),
        NamedKey::PageDown => Some(KeySequence::Number(6)),
        NamedKey::Enter
        | NamedKey::Tab
        | NamedKey::Space
        | NamedKey::Escape
        | NamedKey::Backspace => None,
    }
}

pub const fn function_key(number: u8) -> Option<KeySequence> {
    match number {
        1 => Some(KeySequence::ShortLetter('P')),
        2 => Some(KeySequence::ShortLetter('Q')),
        3 => Some(KeySequence::ShortLetter('R')),
        4 => Some(KeySequence::ShortLetter('S')),
        5 => Some(KeySequence::Number(15)),
        6 => Some(KeySequence::Number(17)),
        7 => Some(KeySequence::Number(18)),
        8 => Some(KeySequence::Number(19)),
        9 => Some(KeySequence::Number(20)),
        10 => Some(KeySequence::Number(21)),
        11 => Some(KeySequence::Number(23)),
        12 => Some(KeySequence::Number(24)),
        _ => None,
    }
}

fn encode_sequence(sequence: KeySequence, modifiers: Modifiers) -> Vec<u8> {
    let code = modifier_code(modifiers);
    let is_plain = code == NO_MODIFIERS_CODE;
    let text = match sequence {
        KeySequence::ShortLetter(letter) if is_plain => format!("\x1bO{letter}"),
        KeySequence::Letter(letter) if is_plain => format!("\x1b[{letter}"),
        KeySequence::Number(number) if is_plain => format!("\x1b[{number}~"),
        KeySequence::ShortLetter(letter) | KeySequence::Letter(letter) => {
            format!("\x1b[1;{code}{letter}")
        }
        KeySequence::Number(number) => format!("\x1b[{number};{code}~"),
    };
    text.into_bytes()
}

pub fn modifier_code(modifiers: Modifiers) -> u8 {
    let shift = u8::from(modifiers.shift) * SHIFT_CODE;
    let alt = u8::from(modifiers.alt) * ALT_CODE;
    let control = u8::from(modifiers.control) * CONTROL_CODE;
    let command = u8::from(modifiers.command) * COMMAND_CODE;
    NO_MODIFIERS_CODE + shift + alt + control + command
}

fn with_alt(bytes: &[u8], modifiers: Modifiers) -> Vec<u8> {
    if !modifiers.alt {
        return bytes.to_vec();
    }
    [&[ESCAPE], bytes].concat()
}
