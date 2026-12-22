use alacritty_terminal::term::TermMode;

use crate::contract::input::{Modifiers, MouseAction, MouseButton, MouseInput};

const LEFT_BUTTON: u8 = 0;
const MIDDLE_BUTTON: u8 = 1;
const RIGHT_BUTTON: u8 = 2;
const NO_BUTTON: u8 = 3;
const MOTION: u8 = 32;
const WHEEL_UP: u8 = 64;
const WHEEL_DOWN: u8 = 65;
const SHIFT: u8 = 4;
const ALT: u8 = 8;
const CONTROL: u8 = 16;
const FIRST_PRINTABLE: usize = 32;
const LAST_SHORT_POSITION: usize = 223;
const LAST_TWO_BYTE_POSITION: usize = 2015;

pub fn encode(input: MouseInput, modes: TermMode) -> Option<Vec<u8>> {
    if !is_reported(input.action, modes) {
        return None;
    }
    let button = button_code(input.action) + modifier_code(input.modifiers);
    let position = Position {
        column: input.point.column + 1,
        row: input.point.visible_row + 1,
    };
    if modes.contains(TermMode::SGR_MOUSE) {
        return Some(position.in_long_form(button, input.action));
    }
    position.in_short_form(short_button(button, input), modes)
}

const fn is_reported(action: MouseAction, modes: TermMode) -> bool {
    match action {
        MouseAction::Move => modes.contains(TermMode::MOUSE_MOTION),
        MouseAction::Drag(_) => {
            modes.intersects(TermMode::MOUSE_MOTION.union(TermMode::MOUSE_DRAG))
        }
        MouseAction::Press(_)
        | MouseAction::Release(_)
        | MouseAction::ScrollUp
        | MouseAction::ScrollDown => modes.intersects(TermMode::MOUSE_MODE),
    }
}

const fn button_code(action: MouseAction) -> u8 {
    match action {
        MouseAction::Press(button) | MouseAction::Release(button) => button_number(button),
        MouseAction::Drag(button) => button_number(button) + MOTION,
        MouseAction::Move => NO_BUTTON + MOTION,
        MouseAction::ScrollUp => WHEEL_UP,
        MouseAction::ScrollDown => WHEEL_DOWN,
    }
}

const fn button_number(button: MouseButton) -> u8 {
    match button {
        MouseButton::Left => LEFT_BUTTON,
        MouseButton::Middle => MIDDLE_BUTTON,
        MouseButton::Right => RIGHT_BUTTON,
    }
}

fn modifier_code(modifiers: Modifiers) -> u8 {
    let shift = u8::from(modifiers.shift) * SHIFT;
    let alt = u8::from(modifiers.alt) * ALT;
    let control = u8::from(modifiers.control) * CONTROL;
    shift + alt + control
}

fn short_button(button: u8, input: MouseInput) -> u8 {
    if matches!(input.action, MouseAction::Release(_)) {
        return NO_BUTTON + modifier_code(input.modifiers);
    }
    button
}

struct Position {
    column: usize,
    row: usize,
}

impl Position {
    fn in_long_form(&self, button: u8, action: MouseAction) -> Vec<u8> {
        let is_release = matches!(action, MouseAction::Release(_));
        let ending = if is_release { 'm' } else { 'M' };
        let Self { column, row } = self;
        format!("\x1b[<{button};{column};{row}{ending}").into_bytes()
    }

    fn in_short_form(&self, button: u8, modes: TermMode) -> Option<Vec<u8>> {
        let button = usize::from(button);
        let has_long_positions = modes.contains(TermMode::UTF8_MOUSE);
        let mut bytes = b"\x1b[M".to_vec();
        for value in [button, self.column, self.row] {
            bytes.extend(short_value(value, has_long_positions)?);
        }
        Some(bytes)
    }
}

fn short_value(value: usize, has_long_positions: bool) -> Option<Vec<u8>> {
    if has_long_positions {
        return two_byte_value(value);
    }
    if value > LAST_SHORT_POSITION {
        return None;
    }
    let byte = u8::try_from(value + FIRST_PRINTABLE).ok()?;
    Some(vec![byte])
}

fn two_byte_value(value: usize) -> Option<Vec<u8>> {
    if value > LAST_TWO_BYTE_POSITION {
        return None;
    }
    let character = u32::try_from(value + FIRST_PRINTABLE)
        .ok()
        .and_then(char::from_u32)?;
    Some(character.to_string().into_bytes())
}
