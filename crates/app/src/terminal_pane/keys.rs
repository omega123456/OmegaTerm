use gpui::{Keystroke, Modifiers as PressedModifiers};
use omegaterm_engine::contract::input::{Key, KeyAction, KeyPress, Modifiers, NamedKey};

const FUNCTION_KEY_PREFIX: char = 'f';

pub fn key_press(keystroke: &Keystroke, action: KeyAction) -> Option<KeyPress> {
    Some(KeyPress {
        key: key(&keystroke.key)?,
        modifiers: modifiers(keystroke.modifiers),
        produced_text: produced_text(keystroke).map(String::from),
        action,
    })
}

pub fn produced_text(keystroke: &Keystroke) -> Option<&str> {
    keystroke
        .key_char
        .as_deref()
        .filter(|text| !text.is_empty() && !text.chars().any(char::is_control))
}

pub const fn modifiers(pressed: PressedModifiers) -> Modifiers {
    Modifiers {
        control: pressed.control,
        alt: pressed.alt,
        shift: pressed.shift,
        command: pressed.platform,
    }
}

fn key(name: &str) -> Option<Key> {
    let named = match name {
        "enter" => NamedKey::Enter,
        "tab" => NamedKey::Tab,
        "space" => NamedKey::Space,
        "escape" => NamedKey::Escape,
        "backspace" => NamedKey::Backspace,
        "delete" => NamedKey::Delete,
        "insert" => NamedKey::Insert,
        "home" => NamedKey::Home,
        "end" => NamedKey::End,
        "pageup" => NamedKey::PageUp,
        "pagedown" => NamedKey::PageDown,
        "left" => NamedKey::Left,
        "right" => NamedKey::Right,
        "up" => NamedKey::Up,
        "down" => NamedKey::Down,
        _ => return function_key(name).or_else(|| character_key(name)),
    };
    Some(Key::Named(named))
}

fn function_key(name: &str) -> Option<Key> {
    name.strip_prefix(FUNCTION_KEY_PREFIX)?
        .parse()
        .ok()
        .map(Key::Function)
}

fn character_key(name: &str) -> Option<Key> {
    let mut characters = name.chars();
    let first = characters.next()?;
    characters.next().is_none().then_some(Key::Character(first))
}
