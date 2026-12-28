use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::application::state::Application;

pub(super) fn key_label(application: &Application, action: ShortcutAction) -> Option<String> {
    let platform = application.platform();
    let keys = application.keys_text_that_acts(action)?;
    Some(short_key_text(keys, platform))
}

pub(super) fn enter_key_label(platform: Platform) -> &'static str {
    match platform {
        Platform::Mac => "↵",
        Platform::Windows => "Enter",
    }
}

pub(super) fn new_tab_key_label(platform: Platform) -> &'static str {
    match platform {
        Platform::Mac => "⌘↵",
        Platform::Windows => "Ctrl+Enter",
    }
}

fn short_key_text(text: String, platform: Platform) -> String {
    if platform != Platform::Mac {
        return text;
    }
    let parts: Vec<&str> = text.split('+').collect();
    let has_ctrl = parts.contains(&"Ctrl");
    let has_option = parts.contains(&"Option");
    let has_shift = parts.contains(&"Shift");
    let has_cmd = parts.contains(&"Cmd");
    let key = parts.last().copied().unwrap_or_default();
    let mut formatted = String::new();
    if has_ctrl {
        formatted.push('⌃');
    }
    if has_option {
        formatted.push('⌥');
    }
    if has_shift {
        formatted.push('⇧');
    }
    if has_cmd {
        formatted.push('⌘');
    }
    formatted.push_str(key);
    formatted
}
