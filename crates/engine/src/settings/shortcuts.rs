use std::collections::BTreeMap;

use enum_map::{EnumMap, enum_map};

use crate::contract::settings::{Settings, ShortcutChange, ShortcutKeys};
use crate::contract::shells::Platform;
use crate::contract::shortcuts::{KeyCombination, ShortcutAction, ShortcutChanges};

type PlatformChanges = BTreeMap<ShortcutAction, Option<KeyCombination>>;

const FISH_MODIFIER_NAMES: Platform = Platform::Windows;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Shortcuts {
    platform: Platform,
    keys: EnumMap<ShortcutAction, Option<KeyCombination>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeysVerdict {
    Free,
    NeededForTyping,
    TakenBy(ShortcutAction),
    UsedByFish(&'static str),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SharedKeys {
    pub first: ShortcutAction,
    pub second: ShortcutAction,
    pub keys: KeyCombination,
}

impl Shortcuts {
    pub fn on(platform: Platform, settings: &Settings) -> Self {
        Self::with_changes(platform, &settings.shortcuts)
    }

    fn with_changes(platform: Platform, changes: &ShortcutChanges) -> Self {
        Self {
            platform,
            keys: enum_map! { action => shortcut_keys(action, platform, changes) },
        }
    }

    pub fn keys_for(&self, action: ShortcutAction) -> Option<KeyCombination> {
        self.keys[action]
    }

    pub fn action_for(&self, keys: KeyCombination) -> Option<ShortcutAction> {
        ShortcutAction::ALL
            .iter()
            .copied()
            .find(|action| self.keys[*action] == Some(keys))
    }

    pub fn keys_that_act(&self, action: ShortcutAction) -> Option<KeyCombination> {
        self.keys_for(action)
            .filter(|keys| self.action_for(*keys) == Some(action))
    }

    pub fn is_changed(&self, action: ShortcutAction) -> bool {
        self.keys[action] != action.default_keys(self.platform)
    }

    pub fn judge(&self, action: ShortcutAction, keys: KeyCombination) -> KeysVerdict {
        if !keys.can_be_shortcut() {
            return KeysVerdict::NeededForTyping;
        }
        if let Some(owner) = self.other_owner_of(keys, action) {
            return KeysVerdict::TakenBy(owner);
        }
        fish_use_of(keys).map_or(KeysVerdict::Free, KeysVerdict::UsedByFish)
    }

    fn other_owner_of(
        &self,
        keys: KeyCombination,
        action: ShortcutAction,
    ) -> Option<ShortcutAction> {
        self.action_for(keys).filter(|owner| *owner != action)
    }

    pub fn shared_keys(&self) -> Vec<SharedKeys> {
        ShortcutAction::ALL
            .iter()
            .filter_map(|action| self.shared_with_earlier_action(*action))
            .collect()
    }

    fn shared_with_earlier_action(&self, action: ShortcutAction) -> Option<SharedKeys> {
        let keys = self.keys_for(action)?;
        let earlier_owner = self.other_owner_of(keys, action)?;
        Some(SharedKeys {
            first: earlier_owner,
            second: action,
            keys,
        })
    }
}

fn shortcut_keys(
    action: ShortcutAction,
    platform: Platform,
    changes: &ShortcutChanges,
) -> Option<KeyCombination> {
    if action.is_retired() {
        return None;
    }
    if let Some(changed_keys) = changes[platform].get(&action) {
        return *changed_keys;
    }
    action
        .default_keys(platform)
        .filter(|keys| !gives_way(action, *keys, &changes[platform]))
}

fn gives_way(
    action: ShortcutAction,
    default_keys: KeyCombination,
    changes: &PlatformChanges,
) -> bool {
    let is_chosen_for_another_action = changes
        .iter()
        .filter(|(changed, _)| !changed.is_retired())
        .any(|(_, chosen_keys)| *chosen_keys == Some(default_keys));
    action == ShortcutAction::CommandPalette && is_chosen_for_another_action
}

impl KeysVerdict {
    pub fn explanation(self, keys: &str) -> Option<String> {
        match self {
            Self::Free => None,
            Self::NeededForTyping => Some(format!("{keys} alone is needed for typing.")),
            Self::TakenBy(owner) => Some(format!(
                "{keys} is already \"{}\", which would lose its keys.",
                owner.label()
            )),
            Self::UsedByFish(fish_use) => {
                Some(format!("In fish, {keys} {fish_use}. You would lose that."))
            }
        }
    }
}

pub fn with_shortcut(mut changes: ShortcutChanges, change: ShortcutChange) -> ShortcutChanges {
    let ShortcutChange {
        platform,
        action,
        keys,
    } = change;
    if action.is_retired() {
        return changes;
    }
    let default_keys = action.default_keys(platform);
    let new_keys = match keys {
        ShortcutKeys::Default => default_keys,
        ShortcutKeys::Removed => None,
        ShortcutKeys::Changed(keys) => Some(keys),
    };
    let shortcuts = Shortcuts::with_changes(platform, &changes);
    let previous_owner = new_keys.and_then(|keys| shortcuts.other_owner_of(keys, action));
    let platform_changes = &mut changes[platform];
    platform_changes.extend(previous_owner.map(|owner| (owner, None)));
    platform_changes.insert(action, new_keys);
    if new_keys == default_keys {
        platform_changes.remove(&action);
    }
    changes
}

pub fn fish_use_of(keys: KeyCombination) -> Option<&'static str> {
    match keys.text(FISH_MODIFIER_NAMES).as_str() {
        "Alt+Up" => Some("finds earlier uses of a word"),
        "Alt+Down" => Some("finds later uses of a word"),
        "Alt+Left" => Some("moves back a word"),
        "Alt+Right" => Some("moves on a word"),
        "Alt+E" => Some("opens the command in an editor"),
        "Alt+S" => Some("puts sudo in front"),
        "Alt+L" => Some("lists the folder"),
        "Alt+D" => Some("deletes the next word"),
        "Alt+Enter" => Some("adds a line"),
        "Ctrl+A" => Some("goes to the start"),
        "Ctrl+C" => Some("cancels the command"),
        "Ctrl+D" => Some("closes the shell"),
        "Ctrl+E" => Some("goes to the end"),
        "Ctrl+F" => Some("accepts the suggestion"),
        "Ctrl+K" => Some("deletes to the end"),
        "Ctrl+L" => Some("clears the screen"),
        "Ctrl+R" => Some("searches the history"),
        "Ctrl+S" => Some("searches the suggestions"),
        "Ctrl+U" => Some("deletes to the start"),
        "Ctrl+W" => Some("deletes the last part"),
        "Ctrl+Z" => Some("undoes your last edit"),
        "Ctrl+Shift+Z" => Some("redoes an edit"),
        _ => None,
    }
}
