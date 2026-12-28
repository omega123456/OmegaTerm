use gpui::Keystroke;
use omegaterm_app::actions::{key_called, pressed_action, tries_control_paste};
use omegaterm_engine::contract::input::{Key, NamedKey};
use omegaterm_engine::contract::settings::{Settings, ShortcutChange, ShortcutKeys};
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::{KeyCombination, ShortcutAction};
use omegaterm_engine::settings::shortcuts::{Shortcuts, with_shortcut};

fn action_on(platform: Platform, keystroke: &Keystroke) -> Option<ShortcutAction> {
    let shortcuts = Shortcuts::on(platform, &Settings::default());
    pressed_action(keystroke, &shortcuts, platform)
}

fn shortcuts_with(platform: Platform, keys_to_split: &str) -> Shortcuts {
    let keys = KeyCombination::read(keys_to_split, platform).unwrap();
    let change = ShortcutChange {
        platform,
        action: ShortcutAction::SplitRight,
        keys: ShortcutKeys::Changed(keys),
    };
    let settings = Settings::default();
    let settings = Settings {
        shortcuts: with_shortcut(settings.shortcuts.clone(), change),
        ..settings
    };
    Shortcuts::on(platform, &settings)
}

fn keystroke(keys: &'static str, text: Option<&str>) -> Keystroke {
    Keystroke {
        key_char: text.map(String::from),
        ..Keystroke::parse(keys).unwrap()
    }
}

#[test]
fn control_v_is_separate_from_the_explicit_paste_binding() {
    for (platform, explicit_paste) in [
        (Platform::Mac, "cmd-v"),
        (Platform::Windows, "ctrl-shift-v"),
    ] {
        let shortcuts = Shortcuts::on(platform, &Settings::default());
        let control_v = keystroke("ctrl-v", None);
        let explicit_paste = keystroke(explicit_paste, None);

        assert_eq!(pressed_action(&control_v, &shortcuts, platform), None);
        assert!(tries_control_paste(&control_v, &shortcuts));
        assert_eq!(
            pressed_action(&explicit_paste, &shortcuts, platform),
            Some(ShortcutAction::Paste)
        );
        assert!(!tries_control_paste(&explicit_paste, &shortcuts));
    }
}

#[test]
fn control_paste_rejects_extra_modifiers() {
    let shortcuts = Shortcuts::on(Platform::Mac, &Settings::default());
    for keys in ["v", "ctrl-shift-v", "ctrl-alt-v", "ctrl-cmd-v"] {
        assert!(!tries_control_paste(&keystroke(keys, None), &shortcuts));
    }
    let mut with_function = keystroke("ctrl-v", None);
    with_function.modifiers.function = true;
    assert!(!tries_control_paste(&with_function, &shortcuts));
}

#[test]
fn assigning_control_v_keeps_control_shift_v_for_paste() {
    let platform = Platform::Windows;
    let shortcuts = shortcuts_with(platform, "Ctrl+V");
    let action = |keys| pressed_action(&keystroke(keys, None), &shortcuts, platform);
    assert_eq!(action("ctrl-v"), Some(ShortcutAction::SplitRight));
    assert_eq!(action("ctrl-shift-v"), Some(ShortcutAction::Paste));
}

#[test]
fn removing_or_changing_paste_releases_control_v() {
    for platform in [Platform::Mac, Platform::Windows] {
        let changed = KeyCombination::read("Ctrl+Shift+K", platform).unwrap();
        for binding in [None, Some(changed)] {
            let mut settings = Settings::default();
            settings.shortcuts[platform].insert(ShortcutAction::Paste, binding);
            let shortcuts = Shortcuts::on(platform, &settings);
            assert!(!tries_control_paste(&keystroke("ctrl-v", None), &shortcuts));
        }
    }
}

#[test]
fn the_key_for_the_agents_uses_the_primary_modifier_and_shift_on_both_platforms() {
    for (platform, key) in [
        (Platform::Mac, "cmd-shift-j"),
        (Platform::Windows, "ctrl-shift-j"),
    ] {
        assert_eq!(
            action_on(platform, &keystroke(key, None)),
            Some(ShortcutAction::AgentOverview)
        );
    }
}

#[test]
fn the_default_find_keys_step_forward_and_back_on_both_platforms() {
    let next = ShortcutAction::FindNext;
    let previous = ShortcutAction::FindPrevious;
    for (platform, keys, action) in [
        (Platform::Mac, "cmd-g", next),
        (Platform::Mac, "cmd-shift-g", previous),
        (Platform::Windows, "f3", next),
        (Platform::Windows, "shift-f3", previous),
    ] {
        assert_eq!(action_on(platform, &keystroke(keys, None)), Some(action));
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
fn an_assigned_option_combination_wins_over_the_character_it_types() {
    let shortcuts = shortcuts_with(Platform::Mac, "Option+V");
    let with_option = keystroke("alt-v", Some("@"));
    let another_character = keystroke("alt-f", Some("["));
    let bare_letter = keystroke("v", Some("v"));

    let action = |keys| pressed_action(keys, &shortcuts, Platform::Mac);
    assert_eq!(action(&with_option), Some(ShortcutAction::SplitRight));
    assert_eq!(action(&another_character), None);
    assert_eq!(action(&bare_letter), None);
}

#[test]
fn on_windows_alt_gr_types_even_when_the_file_assigns_it() {
    let shortcuts = shortcuts_with(Platform::Windows, "Ctrl+Alt+Q");
    let typed_with_alt_gr = keystroke("ctrl-alt-q", Some("@"));

    let action = pressed_action(&typed_with_alt_gr, &shortcuts, Platform::Windows);

    assert_eq!(action, None);
}

#[test]
fn alt_with_a_letter_is_a_shortcut_on_windows() {
    let shortcuts = shortcuts_with(Platform::Windows, "Alt+T");

    let action = pressed_action(&keystroke("alt-t", None), &shortcuts, Platform::Windows);

    assert_eq!(action, Some(ShortcutAction::SplitRight));
}

#[test]
fn keys_of_retired_actions_do_nothing_until_an_active_action_uses_them() {
    let duplicate = ShortcutAction::DuplicatePane;
    let agent = ShortcutAction::NewAgent;
    let mac = Platform::Mac;
    let windows = Platform::Windows;
    let old_defaults = [
        (duplicate, mac, "Cmd+Option+D", keystroke("cmd-alt-d", None)),
        (agent, mac, "Cmd+Shift+A", keystroke("cmd-shift-a", None)),
        (
            duplicate,
            windows,
            "Alt+Shift+D",
            keystroke("alt-shift-d", Some("D")),
        ),
        (
            agent,
            windows,
            "Ctrl+Shift+A",
            keystroke("ctrl-shift-a", Some("A")),
        ),
    ];
    for (retired, platform, keys_text, pressed) in old_defaults {
        assert_eq!(action_on(platform, &pressed), None);
        let keys = KeyCombination::read(keys_text, platform).unwrap();
        let mut settings = Settings::default();
        settings.shortcuts[platform].insert(retired, Some(keys));
        let shortcuts = Shortcuts::on(platform, &settings);
        assert_eq!(pressed_action(&pressed, &shortcuts, platform), None);

        settings.shortcuts[platform].insert(ShortcutAction::SplitRight, Some(keys));
        let shortcuts = Shortcuts::on(platform, &settings);
        assert_eq!(
            pressed_action(&pressed, &shortcuts, platform),
            Some(ShortcutAction::SplitRight)
        );
    }
}

#[test]
fn key_names_become_the_keys_of_the_contract() {
    assert_eq!(key_called("pageup"), Some(Key::Named(NamedKey::PageUp)));
    assert_eq!(key_called("f6"), Some(Key::Function(6)));
    assert_eq!(key_called("f"), Some(Key::Character('f')));
    assert_eq!(key_called("unknown"), None);
}
