use serde::{Deserialize, Serialize};

use super::snapshot::GridPoint;

#[derive(
    Clone, Copy, Debug, Default, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize,
)]
pub struct Modifiers {
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    pub command: bool,
}

named_choices! {
    pub enum NamedKey {
        Enter => "Enter",
        Tab => "Tab",
        Space => "Space",
        Escape => "Escape",
        Backspace => "Backspace",
        Delete => "Delete",
        Insert => "Insert",
        Home => "Home",
        End => "End",
        PageUp => "PageUp",
        PageDown => "PageDown",
        Left => "Left",
        Right => "Right",
        Up => "Up",
        Down => "Down",
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub enum Key {
    Character(char),
    Named(NamedKey),
    Function(u8),
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum KeyAction {
    #[default]
    Press,
    Repeat,
    Release,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeyPress {
    pub key: Key,
    pub modifiers: Modifiers,
    pub produced_text: Option<String>,
    pub action: KeyAction,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MouseAction {
    Press(MouseButton),
    Release(MouseButton),
    Drag(MouseButton),
    Move,
    ScrollUp,
    ScrollDown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MouseInput {
    pub action: MouseAction,
    pub point: GridPoint,
    pub modifiers: Modifiers,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WheelDirection {
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WheelTurn {
    pub direction: WheelDirection,
    pub steps: usize,
    pub point: GridPoint,
    pub modifiers: Modifiers,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PasteStyle {
    #[default]
    KeepLines,
    OneLine,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Paste {
    pub text: String,
    pub style: PasteStyle,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeyboardLayout {
    pub system_name: String,
}
