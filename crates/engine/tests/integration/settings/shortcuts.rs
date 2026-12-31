use std::collections::BTreeSet;

use omegaterm_engine::contract::settings::{
    SettingChange, Settings, SettingsRequest, ShortcutChange, ShortcutKeys,
};
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::{KeyCombination, ShortcutAction, ShortcutChanges};
use omegaterm_engine::settings::shortcut_details::ShortcutGroup;
use omegaterm_engine::settings::shortcuts::{KeysVerdict, Shortcuts, fish_use_of, with_shortcut};

use super::support::{Home, read};

const LEGACY_BINDINGS: &str = r#"[shortcuts.mac]
duplicate_pane = "Cmd+Shift+M" # my old pane shortcut
new_agent = "Cmd+Shift+K" # my old agent shortcut

[shortcuts.windows]
duplicate_pane = "Ctrl+Shift+M" # my old Windows shortcut
new_agent = "Ctrl+Shift+K" # my old Windows agent shortcut
"#;
const ACTIONS_WITHOUT_DEFAULT_KEYS: [ShortcutAction; 15] = [
    ShortcutAction::ShowLayouts,
    ShortcutAction::SaveLayout,
    ShortcutAction::ShowSnapshots,
    ShortcutAction::TakeSnapshot,
    ShortcutAction::NewWorktree,
    ShortcutAction::SplitRightInWorktree,
    ShortcutAction::SplitDownInWorktree,
    ShortcutAction::CleanUpWorktrees,
    ShortcutAction::ClosePaneAndRemoveWorktree,
    ShortcutAction::MovePaneToOwnTab,
    ShortcutAction::NewGroup,
    ShortcutAction::MoveTabToNewGroup,
    ShortcutAction::ProjectCommands,
    ShortcutAction::SplitRightHere,
    ShortcutAction::SplitDownHere,
];
const PALETTE_KEYS: [PaletteKeys; 2] = [
    PaletteKeys {
        platform: Platform::Mac,
        default: "Cmd+Shift+P",
        other: "Cmd+Shift+L",
    },
    PaletteKeys {
        platform: Platform::Windows,
        default: "Ctrl+Shift+P",
        other: "Ctrl+Shift+L",
    },
];
const RETIRED_ACTIONS: [ShortcutAction; 2] =
    [ShortcutAction::DuplicatePane, ShortcutAction::NewAgent];
const LEGACY_KEYS: [LegacyKeys; 4] = [
    LegacyKeys {
        action: ShortcutAction::DuplicatePane,
        platform: Platform::Mac,
        former_default: "Cmd+Option+D",
        custom: "Cmd+Shift+M",
    },
    LegacyKeys {
        action: ShortcutAction::DuplicatePane,
        platform: Platform::Windows,
        former_default: "Alt+Shift+D",
        custom: "Ctrl+Shift+M",
    },
    LegacyKeys {
        action: ShortcutAction::NewAgent,
        platform: Platform::Mac,
        former_default: "Cmd+Shift+A",
        custom: "Cmd+Shift+K",
    },
    LegacyKeys {
        action: ShortcutAction::NewAgent,
        platform: Platform::Windows,
        former_default: "Ctrl+Shift+A",
        custom: "Ctrl+Shift+K",
    },
];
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

struct PaletteKeys {
    platform: Platform,
    default: &'static str,
    other: &'static str,
}

impl PaletteKeys {
    fn default_keys(&self) -> KeyCombination {
        KeyCombination::read(self.default, self.platform).unwrap()
    }
}

struct LegacyKeys {
    action: ShortcutAction,
    platform: Platform,
    former_default: &'static str,
    custom: &'static str,
}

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

fn actions_with_default_keys() -> impl Iterator<Item = ShortcutAction> {
    ShortcutGroup::ALL
        .into_iter()
        .flat_map(ShortcutGroup::actions)
        .filter(|action| !ACTIONS_WITHOUT_DEFAULT_KEYS.contains(action))
}

#[test]
fn only_actions_for_stored_layouts_project_commands_and_from_the_menus_have_no_default_keys() {
    for platform in Platform::ALL {
        let shortcuts = Shortcuts::on(*platform, &Settings::default());
        for action in actions_with_default_keys() {
            let default_keys = shortcuts.keys_for(action).unwrap();
            assert!(default_keys.can_be_shortcut());
            assert_eq!(
                default_keys.text(*platform),
                action.default_keys_text(*platform)
            );
        }
        for action in ACTIONS_WITHOUT_DEFAULT_KEYS {
            assert_eq!(shortcuts.keys_for(action), None);
        }
    }
}

#[test]
fn default_keys_clash_neither_with_each_other_nor_with_fish() {
    for platform in Platform::ALL {
        let shortcuts = Shortcuts::on(*platform, &Settings::default());
        assert_eq!(shortcuts.shared_keys(), []);
        for action in actions_with_default_keys() {
            let default_keys = shortcuts.keys_for(action).unwrap();
            assert_eq!(shortcuts.judge(action, default_keys), KeysVerdict::Free);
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
fn find_next_and_previous_are_listed_right_after_find() {
    let text_actions = ShortcutGroup::Text.actions();

    assert_eq!(
        text_actions[2..5],
        [
            ShortcutAction::Find,
            ShortcutAction::FindNext,
            ShortcutAction::FindPrevious,
        ]
    );
}

#[test]
fn splits_on_this_computer_are_listed_right_after_the_usual_splits() {
    let pane_actions = ShortcutGroup::Panes.actions();

    assert_eq!(
        pane_actions[..4],
        [
            ShortcutAction::SplitRight,
            ShortcutAction::SplitDown,
            ShortcutAction::SplitRightHere,
            ShortcutAction::SplitDownHere,
        ]
    );
    assert_eq!(
        ShortcutAction::SplitRightHere.label(),
        "Split right on this computer"
    );
    assert_eq!(
        ShortcutAction::SplitDownHere.label(),
        "Split down on this computer"
    );
}

#[test]
fn find_next_and_previous_have_the_planned_keys() {
    let next = ShortcutAction::FindNext;
    let previous = ShortcutAction::FindPrevious;

    assert_eq!(next.label(), "Find next");
    assert_eq!(previous.label(), "Find previous");
    assert_eq!(next.default_keys_text(Platform::Mac), "Cmd+G");
    assert_eq!(previous.default_keys_text(Platform::Mac), "Cmd+Shift+G");
    assert_eq!(next.default_keys_text(Platform::Windows), "F3");
    assert_eq!(previous.default_keys_text(Platform::Windows), "Shift+F3");
}

#[test]
fn scroll_to_bottom_has_the_planned_keys() {
    let scroll = ShortcutAction::ScrollToBottom;

    assert_eq!(scroll.label(), "Scroll to bottom");
    assert_eq!(scroll.group(), ShortcutGroup::Text);
    assert_eq!(scroll.default_keys_text(Platform::Mac), "Cmd+End");
    assert_eq!(
        scroll.default_keys_text(Platform::Windows),
        "Ctrl+Shift+End"
    );
}

#[test]
fn commands_from_the_menus_are_listed_with_what_they_change() {
    let last_of = |group: ShortcutGroup, count| {
        let actions = group.actions();
        actions[actions.len() - count..].to_vec()
    };

    assert_eq!(
        last_of(ShortcutGroup::Panes, 4),
        [
            ShortcutAction::SplitRightInWorktree,
            ShortcutAction::SplitDownInWorktree,
            ShortcutAction::ClosePaneAndRemoveWorktree,
            ShortcutAction::MovePaneToOwnTab,
        ]
    );
    assert_eq!(
        last_of(ShortcutGroup::Tabs, 3),
        [
            ShortcutAction::NewWorktree,
            ShortcutAction::NewGroup,
            ShortcutAction::MoveTabToNewGroup,
        ]
    );
    assert_eq!(
        last_of(ShortcutGroup::Window, 2),
        [
            ShortcutAction::CleanUpWorktrees,
            ShortcutAction::CommandPalette,
        ]
    );
}

#[test]
fn the_settings_file_gives_keys_to_actions_without_default_keys() {
    for platform in Platform::ALL {
        for action in ACTIONS_WITHOUT_DEFAULT_KEYS {
            let saved = read(&format!("[shortcuts.{platform}]\n{action} = \"F9\"\n"));
            let shortcuts = Shortcuts::on(*platform, &saved.settings);
            assert!(saved.problems.is_empty(), "{action}");
            assert_eq!(shortcuts.action_for(keys("F9")), Some(action));
        }
    }
}

#[test]
fn a_persons_own_use_of_a_find_key_wins_over_the_new_default() {
    let saved =
        read("[shortcuts.mac]\nsplit_right = \"Cmd+G\"\n[shortcuts.windows]\nzoom = \"F3\"\n");
    let choices = [
        (Platform::Mac, "Cmd+G", ShortcutAction::SplitRight),
        (Platform::Windows, "F3", ShortcutAction::Zoom),
    ];

    for (platform, keys_text, chosen) in choices {
        let shortcuts = Shortcuts::on(platform, &saved.settings);
        let shared = KeyCombination::read(keys_text, platform).unwrap();
        assert_eq!(shortcuts.action_for(shared), Some(chosen));
        assert_eq!(shortcuts.keys_that_act(chosen), Some(shared));
        assert_eq!(shortcuts.keys_that_act(ShortcutAction::FindNext), None);
        assert!(
            shortcuts
                .keys_that_act(ShortcutAction::FindPrevious)
                .is_some()
        );
    }
}

#[test]
fn the_palette_takes_the_keys_that_project_commands_had() {
    let palette = ShortcutAction::CommandPalette;
    assert_eq!(palette.label(), "Command palette");
    assert_eq!(ShortcutAction::ProjectCommands.label(), "Project commands");

    for keys in PALETTE_KEYS {
        let shortcuts = Shortcuts::on(keys.platform, &Settings::default());
        assert_eq!(palette.default_keys_text(keys.platform), keys.default);
        assert_eq!(shortcuts.action_for(keys.default_keys()), Some(palette));
        assert_eq!(shortcuts.keys_for(ShortcutAction::ProjectCommands), None);
        assert!(!shortcuts.is_changed(ShortcutAction::ProjectCommands));
    }
}

#[test]
fn a_persons_own_use_of_the_palette_keys_wins_without_a_reported_problem() {
    for keys in PALETTE_KEYS {
        for chosen in [ShortcutAction::Zoom, ShortcutAction::ProjectCommands] {
            let platform = keys.platform;
            let saved = read(&format!(
                "[shortcuts.{platform}]\n{chosen} = \"{}\"\n",
                keys.default
            ));
            let shortcuts = Shortcuts::on(platform, &saved.settings);
            assert!(saved.problems.is_empty(), "{chosen}");
            assert_eq!(shortcuts.shared_keys(), []);
            assert_eq!(shortcuts.action_for(keys.default_keys()), Some(chosen));
            assert_eq!(shortcuts.keys_for(ShortcutAction::CommandPalette), None);
        }
    }
}

#[test]
fn a_clash_that_the_person_wrote_with_the_palette_is_still_reported() {
    let saved = read("[shortcuts.mac]\nzoom = \"Cmd+K\"\ncommand_palette = \"Cmd+K\"\n");

    assert_eq!(saved.problems.len(), 1);
}

#[test]
fn a_changed_project_commands_key_keeps_working_beside_the_palette() {
    for keys in PALETTE_KEYS {
        let platform = keys.platform;
        let saved = read(&format!(
            "[shortcuts.{platform}]\nproject_commands = \"{}\"\n",
            keys.other
        ));
        let shortcuts = Shortcuts::on(platform, &saved.settings);
        let other = KeyCombination::read(keys.other, platform).unwrap();
        assert!(saved.problems.is_empty());
        assert_eq!(
            shortcuts.action_for(other),
            Some(ShortcutAction::ProjectCommands)
        );
        assert_eq!(
            shortcuts.action_for(keys.default_keys()),
            Some(ShortcutAction::CommandPalette)
        );
    }
}

#[test]
fn the_palette_gets_its_keys_back_when_they_are_free_or_reset() {
    let palette = ShortcutAction::CommandPalette;
    let zoom = ShortcutAction::Zoom;
    let palette_keys = keys("Cmd+Shift+P");
    let mut taken = ShortcutChanges::default();
    taken[Platform::Mac].insert(zoom, Some(palette_keys));

    let freed = with_shortcut(taken.clone(), change(zoom, ShortcutKeys::Default));
    assert_eq!(with_changes(freed).keys_for(palette), Some(palette_keys));

    assert!(with_changes(taken.clone()).is_changed(palette));
    let reset = with_changes(with_shortcut(taken, change(palette, ShortcutKeys::Default)));
    assert_eq!(reset.keys_for(palette), Some(palette_keys));
    assert_eq!(reset.keys_for(zoom), None);
}

#[test]
fn the_agent_overview_can_take_a_key_then_be_cleared_and_restored() {
    let overview = ShortcutAction::AgentOverview;
    assert_eq!(overview.default_keys_text(Platform::Mac), "Cmd+Shift+J");
    assert_eq!(
        overview.default_keys_text(Platform::Windows),
        "Ctrl+Shift+J"
    );
    assert_eq!(overview.label(), "Agent overview");

    let taking = keys("Cmd+I");
    let saved = read("[shortcuts.mac]\nagent_overview = \"Cmd+I\"\nnotifications = \"\"\n");
    let shortcuts = Shortcuts::on(Platform::Mac, &saved.settings);
    assert!(saved.problems.is_empty());
    assert_eq!(shortcuts.keys_for(overview), Some(taking));
    assert_eq!(shortcuts.action_for(taking), Some(overview));

    let defaults = Shortcuts::on(Platform::Mac, &Settings::default());
    assert!(
        defaults
            .judge(overview, taking)
            .explanation("Cmd+I")
            .is_some()
    );
    let changed = with_shortcut(
        ShortcutChanges::default(),
        change(overview, ShortcutKeys::Changed(taking)),
    );
    assert_eq!(
        with_changes(changed.clone()).keys_for(ShortcutAction::Notifications),
        None
    );

    let cleared = with_shortcut(changed, change(overview, ShortcutKeys::Removed));
    assert_eq!(with_changes(cleared.clone()).keys_for(overview), None);
    let restored = with_shortcut(cleared, change(overview, ShortcutKeys::Default));
    assert_eq!(
        with_changes(restored).keys_for(overview),
        Some(keys("Cmd+Shift+J"))
    );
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
fn the_keys_page_groups_every_action_except_the_retired_ones() {
    let groups = ShortcutGroup::ALL.map(ShortcutGroup::actions);
    let counts = groups.each_ref().map(Vec::len);
    let visible: BTreeSet<_> = groups.into_iter().flatten().collect();

    assert_eq!(counts, [20, 11, 3, 8, 7]);
    assert_eq!(
        visible.len(),
        ShortcutAction::ALL.len() - RETIRED_ACTIONS.len()
    );
    assert!(
        RETIRED_ACTIONS
            .iter()
            .all(|action| !visible.contains(action))
    );
    assert_eq!(ShortcutGroup::Agents.label(), "Agents");
}

#[test]
fn keys_of_retired_actions_are_read_but_do_not_reserve_shortcuts() {
    let loaded = read(LEGACY_BINDINGS);
    let active = ShortcutAction::SplitRight;
    assert!(loaded.problems.is_empty());

    for legacy in LEGACY_KEYS {
        let retired = legacy.action;
        let platform = legacy.platform;
        let former_default = KeyCombination::read(legacy.former_default, platform).unwrap();
        let custom = KeyCombination::read(legacy.custom, platform).unwrap();
        assert_eq!(
            loaded.settings.shortcuts[platform].get(&retired),
            Some(&Some(custom))
        );
        let shortcuts = Shortcuts::on(platform, &loaded.settings);
        assert_eq!(retired.default_keys(platform), None);
        assert_eq!(shortcuts.keys_for(retired), None);
        assert_eq!(shortcuts.action_for(former_default), None);
        assert_eq!(shortcuts.action_for(custom), None);
        assert_eq!(shortcuts.judge(active, former_default), KeysVerdict::Free);
        assert_eq!(shortcuts.judge(active, custom), KeysVerdict::Free);
    }
}

#[test]
fn a_reused_key_and_a_keys_page_reset_leave_legacy_text_alone() {
    let home = Home::with_settings(LEGACY_BINDINGS);
    let active = ShortcutAction::SplitRight;
    let custom = keys(LEGACY_KEYS[0].custom);
    let taking = change(active, ShortcutKeys::Changed(custom));

    let edited = home.text_after_request(SettingsRequest::Change(SettingChange::Shortcut(taking)));
    let loaded = read(&edited);
    assert!(loaded.problems.is_empty());
    assert_eq!(
        Shortcuts::on(Platform::Mac, &loaded.settings).action_for(custom),
        Some(active)
    );

    let reset = home.text_after_request(SettingsRequest::RestoreShortcuts(Platform::Mac));
    assert_eq!(reset, LEGACY_BINDINGS);
}

#[test]
fn a_change_to_a_retired_action_cannot_take_an_active_key() {
    let original = read(LEGACY_BINDINGS).settings.shortcuts;
    let active_keys = keys("Cmd+D");

    for retired in RETIRED_ACTIONS {
        let taking = change(retired, ShortcutKeys::Changed(active_keys));
        assert_eq!(with_shortcut(original.clone(), taking), original);
    }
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
