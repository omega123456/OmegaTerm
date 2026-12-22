use std::collections::BTreeSet;

use omegaterm_engine::contract::settings::{Settings, ShortcutChange, ShortcutKeys};
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::{KeyCombination, ShortcutAction, ShortcutChanges};
use omegaterm_engine::settings::shortcut_details::ShortcutGroup;
use omegaterm_engine::settings::shortcuts::{KeysVerdict, Shortcuts, fish_use_of, with_shortcut};

const FISH_KEYS: [&str; 22] = [
    "Alt+Up",
    "Alt+Down",
    "Alt+Left",
    "Alt+Right",
    "Alt+E",
    "Alt+S",
    "Alt+L",
    "Alt+D",
    "Alt+Enter",
    "Ctrl+A",
    "Ctrl+C",
    "Ctrl+D",
    "Ctrl+E",
    "Ctrl+F",
    "Ctrl+K",
    "Ctrl+L",
    "Ctrl+R",
    "Ctrl+S",
    "Ctrl+U",
    "Ctrl+W",
    "Ctrl+Z",
    "Ctrl+Shift+Z",
];

fn keys(text: &str) -> KeyCombination {
    KeyCombination::read(text, Platform::Mac).unwrap()
}

fn change(action: ShortcutAction, keys: ShortcutKeys) -> ShortcutChange {
    ShortcutChange {
        platform: Platform::Mac,
        action,
        keys,
    }
}

fn with_changes(shortcuts: ShortcutChanges) -> Shortcuts {
    let settings = Settings {
        shortcuts,
        ..Settings::default()
    };
    Shortcuts::on(Platform::Mac, &settings)
}

#[test]
fn every_action_has_usable_default_keys_on_both_systems() {
    for platform in Platform::ALL {
        let shortcuts = Shortcuts::on(*platform, &Settings::default());
        for action in ShortcutAction::ALL {
            let default_keys = shortcuts.keys_for(*action).unwrap();
            assert!(default_keys.can_be_shortcut());
            assert_eq!(
                default_keys.text(*platform),
                action.default_keys_text(*platform)
            );
        }
    }
}

#[test]
fn default_keys_clash_neither_with_each_other_nor_with_fish() {
    for platform in Platform::ALL {
        let shortcuts = Shortcuts::on(*platform, &Settings::default());
        assert_eq!(shortcuts.shared_keys(), []);
        for action in ShortcutAction::ALL {
            let default_keys = shortcuts.keys_for(*action).unwrap();
            assert_eq!(shortcuts.judge(*action, default_keys), KeysVerdict::Free);
        }
    }
}

#[test]
fn all_listed_fish_keys_are_known_on_both_systems() {
    for text in FISH_KEYS {
        let on_windows = KeyCombination::read(text, Platform::Windows).unwrap();
        let on_mac = KeyCombination::read(&text.replace("Alt", "Option"), Platform::Mac).unwrap();
        assert!(fish_use_of(on_windows).is_some(), "{text}");
        assert_eq!(fish_use_of(on_mac), fish_use_of(on_windows));
    }
}

#[test]
fn the_newest_shortcuts_have_the_planned_keys() {
    let reopen = ShortcutAction::ReopenClosed;

    assert_eq!(reopen.default_keys_text(Platform::Mac), "Cmd+Shift+T");
    assert_eq!(reopen.default_keys_text(Platform::Windows), "Alt+Shift+Z");
    assert_eq!(reopen.label(), "Reopen what you just closed");
    assert_eq!(ShortcutAction::Find.label(), "Find in this pane");
}

#[test]
fn keys_that_are_taken_are_explained() {
    let shortcuts = Shortcuts::on(Platform::Mac, &Settings::default());
    let explained = |text| {
        shortcuts
            .judge(ShortcutAction::Zoom, keys(text))
            .explanation(text)
    };

    assert_eq!(
        explained("Cmd+D").unwrap(),
        "Cmd+D is already \"Split right\", which would lose its keys."
    );
    assert_eq!(
        explained("Ctrl+R").unwrap(),
        "In fish, Ctrl+R searches the history. You would lose that."
    );
    assert_eq!(
        explained("Shift+D").unwrap(),
        "Shift+D alone is needed for typing."
    );
    assert_eq!(explained("Cmd+Shift+M"), None);
}

#[test]
fn taking_keys_removes_them_from_their_old_action() {
    let taking = change(ShortcutAction::Zoom, ShortcutKeys::Changed(keys("Cmd+D")));

    let shortcuts = with_changes(with_shortcut(ShortcutChanges::default(), taking));

    assert_eq!(shortcuts.keys_for(ShortcutAction::SplitRight), None);
    assert_eq!(
        shortcuts.action_for(keys("Cmd+D")),
        Some(ShortcutAction::Zoom)
    );
    assert!(shortcuts.is_changed(ShortcutAction::Zoom));
    assert!(!shortcuts.is_changed(ShortcutAction::Find));
}

#[test]
fn going_back_to_the_default_keys_forgets_the_change() {
    let removed = with_shortcut(
        ShortcutChanges::default(),
        change(ShortcutAction::Zoom, ShortcutKeys::Removed),
    );
    assert_eq!(removed[Platform::Mac].len(), 1);

    let restored = with_shortcut(removed, change(ShortcutAction::Zoom, ShortcutKeys::Default));
    assert_eq!(restored, ShortcutChanges::default());
}

#[test]
fn every_action_belongs_to_one_group_of_the_keys_page() {
    let counts = ShortcutGroup::ALL.map(|group| group.actions().len());

    assert_eq!(counts, [14, 8, 3, 5, 1]);
    assert_eq!(counts.iter().sum::<usize>(), ShortcutAction::ALL.len());
    assert_eq!(ShortcutGroup::Agents.label(), "Agents");
}

#[test]
fn every_action_has_its_own_label() {
    let labels: BTreeSet<&str> = ShortcutAction::ALL
        .iter()
        .map(|action| action.label())
        .collect();

    assert_eq!(labels.len(), ShortcutAction::ALL.len());
    assert!(labels.iter().all(|label| !label.is_empty()));
}

#[test]
fn every_group_has_its_own_label() {
    let labels = ShortcutGroup::ALL.map(ShortcutGroup::label);

    assert_eq!(labels, ["Panes", "Tabs", "Agents", "Text", "Window"]);
}
