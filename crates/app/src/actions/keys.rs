use gpui::Keystroke;
use omegaterm_engine::contract::input::{Key, Modifiers, NamedKey};
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::{KeyCombination, ShortcutAction};
use omegaterm_engine::settings::shortcuts::Shortcuts;

use crate::terminal_pane::keys::modifiers;

const FUNCTION_KEY_PREFIX: char = 'f';
const CONTROL_PASTE_KEY: &str = "v";
const KEY_TO_LEAVE_A_PANE: Key = Key::Function(6);

pub struct RecordedKeys {
    pub keys: KeyCombination,
    pub typed_character: Option<String>,
    pub is_needed_for_typing: bool,
}

impl RecordedKeys {
    pub fn typed_text(&self, platform: Platform) -> Option<String> {
        let character = self.typed_character.as_ref()?;
        let keys = self.keys.text(platform);
        Some(format!("{keys} types {character} on this keyboard."))
    }
}

struct PressedKeys {
    as_reported: KeyCombination,
    as_printed: KeyCombination,
}

pub fn pressed_action(
    keystroke: &Keystroke,
    shortcuts: &Shortcuts,
    platform: Platform,
) -> Option<ShortcutAction> {
    if is_needed_for_typing(keystroke, platform) {
        return None;
    }
    let pressed = pressed_keys(keystroke)?;
    shortcuts
        .action_for(pressed.as_reported)
        .or_else(|| shortcuts.action_for(pressed.as_printed))
}

pub fn tries_control_paste(keystroke: &Keystroke, shortcuts: &Shortcuts) -> bool {
    let control_only = gpui::Modifiers {
        control: true,
        ..gpui::Modifiers::default()
    };
    let is_control_v = keystroke.key == CONTROL_PASTE_KEY && keystroke.modifiers == control_only;
    is_control_v && !shortcuts.is_changed(ShortcutAction::Paste)
}

pub fn recorded_keys(keystroke: &Keystroke, platform: Platform) -> Option<RecordedKeys> {
    pressed_keys(keystroke).map(|pressed| RecordedKeys {
        keys: pressed.as_printed,
        typed_character: typed_character(keystroke, platform).map(String::from),
        is_needed_for_typing: is_needed_for_typing(keystroke, platform),
    })
}

pub fn is_plain_function_key(keystroke: &Keystroke) -> bool {
    let held = keystroke.modifiers;
    let has_strong_modifier = held.control || held.alt || held.platform;
    let is_function_key = matches!(key_called(&keystroke.key), Some(Key::Function(_)));
    is_function_key && !has_strong_modifier
}

fn pressed_keys(keystroke: &Keystroke) -> Option<PressedKeys> {
    let held = modifiers(keystroke.modifiers);
    let key = key_called(&keystroke.key)?;
    let as_reported = KeyCombination::new(held, key);
    let with_shift = Modifiers {
        shift: true,
        ..held
    };
    let as_printed = key_printed_below(key).map_or(as_reported, |printed| {
        KeyCombination::new(with_shift, printed)
    });
    Some(PressedKeys {
        as_reported,
        as_printed,
    })
}

fn is_needed_for_typing(keystroke: &Keystroke, platform: Platform) -> bool {
    let has_option_on_a_mac = platform == Platform::Mac && keystroke.modifiers.alt;
    typed_character(keystroke, platform).is_some() && !has_option_on_a_mac
}

fn typed_character(keystroke: &Keystroke, platform: Platform) -> Option<&str> {
    let is_printed_key = keystroke.key.chars().count() == 1;
    let can_type = is_printed_key && types_text_with(keystroke.modifiers, platform);
    keystroke
        .key_char
        .as_deref()
        .filter(|text| can_type && !text.is_empty())
}

const fn types_text_with(held: gpui::Modifiers, platform: Platform) -> bool {
    if held.platform {
        return false;
    }
    match platform {
        Platform::Mac => !held.control,
        Platform::Windows => held.control == held.alt,
    }
}

pub fn key_called(name: &str) -> Option<Key> {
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
        _ => return function_key(name).or_else(|| single_character(name)),
    };
    Some(Key::Named(named))
}

fn function_key(name: &str) -> Option<Key> {
    let number = name.strip_prefix(FUNCTION_KEY_PREFIX)?.parse().ok()?;
    Some(Key::Function(number))
}

fn single_character(name: &str) -> Option<Key> {
    let mut characters = name.chars();
    let character = characters.next()?;
    let is_only_one = characters.next().is_none();
    is_only_one.then_some(Key::Character(character))
}

const fn key_printed_below(key: Key) -> Option<Key> {
    let Key::Character(character) = key else {
        return None;
    };
    let printed = match character {
        '}' => ']',
        '{' => '[',
        '|' => '\\',
        ':' => ';',
        '"' => '\'',
        '<' => ',',
        '>' => '.',
        '?' => '/',
        '+' => '=',
        '_' => '-',
        '~' => '`',
        '!' => '1',
        '@' => '2',
        '#' => '3',
        '$' => '4',
        '%' => '5',
        '^' => '6',
        '&' => '7',
        '*' => '8',
        '(' => '9',
        ')' => '0',
        _ => return None,
    };
    Some(Key::Character(printed))
}

pub fn leaves_the_pane(keys: KeyCombination, platform: Platform) -> bool {
    keys == keys_to_leave_a_pane(platform)
}

pub fn keys_to_leave_a_pane(platform: Platform) -> KeyCombination {
    let modifiers = Modifiers {
        command: platform == Platform::Mac,
        control: platform == Platform::Windows,
        ..Modifiers::default()
    };
    KeyCombination::new(modifiers, KEY_TO_LEAVE_A_PANE)
}
