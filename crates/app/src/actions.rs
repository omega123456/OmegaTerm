mod availability;
mod control_paste;
mod keys;
mod shortcut_actions;

pub use availability::Availability;
pub use control_paste::{ClipboardFormats, ClipboardInspection};
pub(crate) use control_paste::{ControlPaste, read_control_paste};
pub use keys::{
    RecordedKeys, is_plain_function_key, key_called, keys_to_leave_a_pane, leaves_the_pane,
    pressed_action, recorded_keys, tries_control_paste,
};
pub use shortcut_actions::{PaneShortcut, run_in_pane, run_shortcut};
