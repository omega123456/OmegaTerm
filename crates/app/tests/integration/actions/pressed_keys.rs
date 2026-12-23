use gpui::Keystroke;
use omegaterm_app::actions::{key_called, pressed_action};
use omegaterm_engine::contract::input::{Key, NamedKey};
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::settings::shortcuts::Shortcuts;

fn action_on(platform: Platform, keystroke: &Keystroke) -> Option<ShortcutAction> {
    let shortcuts = Shortcuts::on(platform, &Settings::default());
    pressed_action(keystroke, &shortcuts, platform)
}

fn keystroke(keys: &'static str, text: Option<&str>) -> Keystroke {
    Keystroke {
        key_char: text.map(String::from),
        ..Keystroke::parse(keys).unwrap()
    }
}

#[test]
fn a_bracket_with_shift_is_found_the_way_macos_reports_it() {
    let next_tab = action_on(Platform::Mac, &keystroke("cmd-}", None));
    let previous_tab = action_on(Platform::Mac, &keystroke("cmd-{", None));

    assert_eq!(next_tab, Some(ShortcutAction::NextTab));
    assert_eq!(previous_tab, Some(ShortcutAction::PreviousTab));
}

#[test]
fn a_digit_with_shift_is_found_the_way_windows_reports_it() {
    let action = action_on(Platform::Windows, &keystroke("alt-)", None));

    assert_eq!(action, Some(ShortcutAction::EqualPanes));
}

#[test]
fn keys_that_type_a_character_are_never_a_shortcut() {
    let typed_with_alt_gr = keystroke("ctrl-alt-q", Some("@"));
    let typed_with_option = keystroke("alt-l", Some("@"));

    assert_eq!(action_on(Platform::Windows, &typed_with_alt_gr), None);
    assert_eq!(action_on(Platform::Mac, &typed_with_option), None);
}

#[test]
fn alt_and_shift_with_a_letter_is_a_shortcut_on_windows() {
    let action = action_on(Platform::Windows, &keystroke("alt-shift-d", Some("D")));

    assert_eq!(action, Some(ShortcutAction::DuplicatePane));
}

#[test]
fn key_names_become_the_keys_of_the_contract() {
    assert_eq!(key_called("pageup"), Some(Key::Named(NamedKey::PageUp)));
    assert_eq!(key_called("f6"), Some(Key::Function(6)));
    assert_eq!(key_called("f"), Some(Key::Character('f')));
    assert_eq!(key_called("unknown"), None);
}
