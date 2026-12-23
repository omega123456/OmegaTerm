use gpui::{App, Global, KeyBinding, Keystroke, Modifiers as PressedModifiers, Unbind};
use omegaterm_engine::contract::input::{Key, KeyAction, KeyPress, Modifiers, NamedKey};

pub const KEY_CONTEXT: &str = "TerminalPane";
const FUNCTION_KEY_PREFIX: char = 'f';

struct TakenKey {
    keystroke: &'static str,
    action: &'static str,
}

const KEYS_THAT_GPUI_KIT_TAKES: [TakenKey; 3] = [
    TakenKey {
        keystroke: "tab",
        action: "root::Tab",
    },
    TakenKey {
        keystroke: "shift-tab",
        action: "root::TabPrev",
    },
    TakenKey {
        keystroke: "ctrl-c",
        action: "input::Copy",
    },
];

struct TakenKeysAreGivenBack;

impl Global for TakenKeysAreGivenBack {}

impl TakenKey {
    fn given_back(&self) -> KeyBinding {
        let unbind = Unbind(self.action.into());
        KeyBinding::new(self.keystroke, unbind, Some(KEY_CONTEXT))
    }
}

pub fn give_back_keys_that_gpui_kit_takes(cx: &mut App) {
    if cx.has_global::<TakenKeysAreGivenBack>() {
        return;
    }
    cx.set_global(TakenKeysAreGivenBack);
    cx.bind_keys(KEYS_THAT_GPUI_KIT_TAKES.iter().map(TakenKey::given_back));
}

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
