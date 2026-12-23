use gpui::TestAppContext;
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::settings::{
    SettingChange, Settings, SettingsRequest, ShortcutChange, ShortcutKeys,
};
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::{KeyCombination, ShortcutAction};
use omegaterm_engine::settings::shortcuts::with_shortcut;

use crate::support::sample_application::SampleSetup;

use super::panel_tester::PanelTester;

const HINT: &str = "Esc cancels. Backspace removes the shortcut.";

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

fn row_button(action: ShortcutAction) -> String {
    format!("keys-{action}")
}

#[gpui::test]
fn pressed_keys_become_the_new_shortcut_and_do_nothing_else(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Keys, cx);
    window.click(&row_button(ShortcutAction::SplitRight));
    assert!(window.accessible("Status", HINT).is_some());

    window.press("cmd-shift-k");

    let new_keys = ShortcutKeys::Changed(keys("Cmd+Shift+K"));
    window.assert_changed(&SettingChange::Shortcut(change(
        ShortcutAction::SplitRight,
        new_keys,
    )));
    assert!(window.accessible("Status", HINT).is_none());
}

#[gpui::test]
fn keys_of_another_action_are_taken_only_after_a_question(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Keys, cx);
    let wanted = SettingChange::Shortcut(change(
        ShortcutAction::SplitRight,
        ShortcutKeys::Changed(keys("Cmd+T")),
    ));
    let warning = "Cmd+T is already \"New terminal tab\", which would lose its keys.";

    window.click(&row_button(ShortcutAction::SplitRight));
    window.press("cmd-t");
    assert!(window.accessible("Alert", warning).is_some());
    assert_eq!(window.tab_names().len(), 1);
    window.click("keep-keys");
    assert!(!window.has_changed_setting(&wanted));

    window.click(&row_button(ShortcutAction::SplitRight));
    window.press("cmd-t");
    window.click("use-keys");
    window.assert_changed(&wanted);
}

#[gpui::test]
fn keys_that_fish_uses_are_named(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Keys, cx);

    window.click(&row_button(ShortcutAction::Zoom));
    window.press("ctrl-r");

    let warning = "In fish, Ctrl+R searches the history. You would lose that.";
    assert!(window.accessible("Alert", warning).is_some());
}

#[gpui::test]
fn a_letter_alone_is_refused(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Keys, cx);

    window.click(&row_button(ShortcutAction::Zoom));
    window.press("k");

    let refusal = "K alone is needed for typing. Add Cmd, Ctrl or Option.";
    assert!(window.accessible("Status", refusal).is_some());
}

#[gpui::test]
fn escape_cancels_and_backspace_removes(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Keys, cx);
    let removed = SettingChange::Shortcut(change(ShortcutAction::Zoom, ShortcutKeys::Removed));

    window.click(&row_button(ShortcutAction::Zoom));
    window.press("escape");
    assert!(window.accessible("Status", HINT).is_none());
    assert!(!window.has_changed_setting(&removed));

    window.click(&row_button(ShortcutAction::Zoom));
    window.press("backspace");
    window.assert_changed(&removed);
}

#[gpui::test]
fn changed_shortcuts_can_be_restored_one_by_one_or_together(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Keys, cx);
    let changed = change(ShortcutAction::Zoom, ShortcutKeys::Removed);
    let settings = Settings::default();
    window.use_settings(Settings {
        shortcuts: with_shortcut(settings.shortcuts.clone(), changed),
        ..settings
    });

    window.click("restore-zoom");
    let restored = change(ShortcutAction::Zoom, ShortcutKeys::Default);
    window.assert_changed(&SettingChange::Shortcut(restored));

    window.use_control("Restore all for Mac", "enter");
    assert!(window.has_requested(&SettingsRequest::RestoreShortcuts(Platform::Mac)));
}

#[gpui::test]
fn the_search_finds_actions_and_keys(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Keys, cx);
    window.go_to_with_tab_key("Find an action or keys");

    window.press("z o o m");
    assert!(window.is_on_screen("keys-zoom"));
    assert!(!window.is_on_screen("keys-split_right"));

    window.press("cmd-a c m d + d");
    assert!(window.is_on_screen("keys-split_right"));
    assert!(!window.is_on_screen("keys-zoom"));
}

#[gpui::test]
fn windows_has_its_own_set(cx: &mut TestAppContext) {
    let setup = SampleSetup {
        platform: Platform::Windows,
        ..SampleSetup::default()
    };
    let mut window = PanelTester::open_with(setup, SettingsPage::Keys, cx);

    let label = "Split right: Ctrl+Shift+D. Change";
    assert!(window.accessible("Button", label).is_some());
}
