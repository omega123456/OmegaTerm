use gpui::Keystroke;
use omegaterm_engine::contract::input::{Key, Modifiers, NamedKey};
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::{KeyCombination, ShortcutAction};
use omegaterm_engine::settings::shortcuts::Shortcuts;

const FUNCTION_KEY_PREFIX: char = 'f';
const KEY_TO_LEAVE_A_PANE: Key = Key::Function(6);

struct PressedKeys {
    as_reported: KeyCombination,
    as_printed: KeyCombination,
}

pub fn pressed_action(
    keystroke: &Keystroke,
    shortcuts: &Shortcuts,
    platform: Platform,
) -> Option<ShortcutAction> {
    let pressed = pressed_keys(keystroke, platform)?;
    shortcuts
        .action_for(pressed.as_reported)
        .or_else(|| shortcuts.action_for(pressed.as_printed))
}

pub fn key_combination(keystroke: &Keystroke, platform: Platform) -> Option<KeyCombination> {
    pressed_keys(keystroke, platform).map(|pressed| pressed.as_printed)
}

fn pressed_keys(keystroke: &Keystroke, platform: Platform) -> Option<PressedKeys> {
    if produces_text(keystroke, platform) {
        return None;
    }
    let held = Modifiers {
        control: keystroke.modifiers.control,
        alt: keystroke.modifiers.alt,
        shift: keystroke.modifiers.shift,
        command: keystroke.modifiers.platform,
    };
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

fn produces_text(keystroke: &Keystroke, platform: Platform) -> bool {
    let is_printed_key = keystroke.key.chars().count() == 1;
    let has_text = keystroke
        .key_char
        .as_deref()
        .is_some_and(|text| !text.is_empty());
    is_printed_key && has_text && types_text_with(keystroke.modifiers, platform)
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
