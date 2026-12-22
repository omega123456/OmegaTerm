use crate::contract::input::{Key, KeyAction, KeyPress, Modifiers, NamedKey};

const LEFT_ALT: u32 = 0x0002;
const LEFT_CONTROL: u32 = 0x0008;
const SHIFT: u32 = 0x0010;
const NO_CHARACTER: u32 = 0;

struct WindowsKey {
    virtual_key: u32,
    scan_code: u32,
    character: u32,
}

const ENTER: WindowsKey = WindowsKey {
    virtual_key: 13,
    scan_code: 28,
    character: 13,
};
const TAB: WindowsKey = WindowsKey {
    virtual_key: 9,
    scan_code: 15,
    character: 9,
};
const SPACE: WindowsKey = WindowsKey {
    virtual_key: 32,
    scan_code: 57,
    character: 32,
};
const BACKSPACE: WindowsKey = WindowsKey {
    virtual_key: 8,
    scan_code: 14,
    character: 8,
};
const ESCAPE: WindowsKey = WindowsKey {
    virtual_key: 27,
    scan_code: 1,
    character: 27,
};

pub fn is_needed_for(press: &KeyPress) -> bool {
    let is_plain = press.modifiers == Modifiers::default();
    let is_shift_tab = press.key == Key::Named(NamedKey::Tab) && press.modifiers.shift;
    let is_pressed = press.action != KeyAction::Release;
    is_pressed && !is_plain && !is_shift_tab && windows_key(press.key).is_some()
}

pub fn encode(press: &KeyPress) -> Vec<u8> {
    let Some(key) = windows_key(press.key) else {
        return Vec::new();
    };
    let WindowsKey {
        virtual_key,
        scan_code,
        ..
    } = key;
    let character = typed_character(&key, press.modifiers);
    let state = control_key_state(press.modifiers);
    let key_event =
        |is_down: u8| format!("\x1b[{virtual_key};{scan_code};{character};{is_down};{state};1_");
    [key_event(1), key_event(0)].concat().into_bytes()
}

const fn windows_key(key: Key) -> Option<WindowsKey> {
    match key {
        Key::Named(NamedKey::Enter) => Some(ENTER),
        Key::Named(NamedKey::Tab) => Some(TAB),
        Key::Named(NamedKey::Space) => Some(SPACE),
        Key::Named(NamedKey::Backspace) => Some(BACKSPACE),
        Key::Named(NamedKey::Escape) => Some(ESCAPE),
        _ => None,
    }
}

const fn typed_character(key: &WindowsKey, modifiers: Modifiers) -> u32 {
    let is_control_space = modifiers.control && key.virtual_key == SPACE.virtual_key;
    if is_control_space {
        return NO_CHARACTER;
    }
    key.character
}

fn control_key_state(modifiers: Modifiers) -> u32 {
    let alt = u32::from(modifiers.alt) * LEFT_ALT;
    let control = u32::from(modifiers.control) * LEFT_CONTROL;
    let shift = u32::from(modifiers.shift) * SHIFT;
    alt | control | shift
}
