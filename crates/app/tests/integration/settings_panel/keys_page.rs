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
fn option_with_a_letter_is_taken_after_naming_what_it_types(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Keys, cx);
    let wanted = SettingChange::Shortcut(change(
        ShortcutAction::SplitRight,
        ShortcutKeys::Changed(keys("Option+T")),
    ));
    let warning = "Option+T types † on this keyboard. It won't any more.";

    window.click(&row_button(ShortcutAction::SplitRight));
    window.press("alt-t->†");
    assert!(window.accessible("Alert", warning).is_some());
    assert!(!window.has_changed_setting(&wanted));

    window.click("use-keys");
    window.assert_changed(&wanted);
}

#[gpui::test]
fn one_question_names_both_what_fish_and_what_the_keyboard_lose(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Keys, cx);

    window.click(&row_button(ShortcutAction::Zoom));
    window.press("alt-l->ł");

    let warning = "In fish, Option+L lists the folder. You would lose that. Option+L types ł on this keyboard. It won't any more.";
    assert!(window.accessible("Alert", warning).is_some());
}

#[gpui::test]
fn a_letter_with_shift_only_is_refused_by_its_whole_name(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Keys, cx);

    window.click(&row_button(ShortcutAction::Zoom));
    window.press("shift-k->K");

    let refusal = "Shift+K alone is needed for typing. Add Cmd, Ctrl or Option.";
    assert!(window.accessible("Status", refusal).is_some());
}

#[gpui::test]
fn on_windows_alt_with_a_letter_is_taken_and_alt_gr_stays_typing(cx: &mut TestAppContext) {
    let setup = SampleSetup {
        platform: Platform::Windows,
        ..SampleSetup::default()
    };
    let mut window = PanelTester::open_with(setup, SettingsPage::Keys, cx);
    let alt_t = ShortcutChange {
        platform: Platform::Windows,
        action: ShortcutAction::SplitRight,
        keys: ShortcutKeys::Changed(KeyCombination::read("Alt+T", Platform::Windows).unwrap()),
    };

    window.click(&row_button(ShortcutAction::SplitRight));
    window.press("ctrl-alt-q->@");
    let refusal = "Ctrl+Alt+Q types @ on this keyboard. Choose other keys.";
    assert!(window.accessible("Status", refusal).is_some());

    window.press("alt-t");
    window.assert_changed(&SettingChange::Shortcut(alt_t));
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

    window.use_control("Reset Zoom pane, and back to Cmd+Shift+Enter", "enter");
    let restored = change(ShortcutAction::Zoom, ShortcutKeys::Default);
    window.assert_changed(&SettingChange::Shortcut(restored));

    window.use_control("Reset this page", "enter");
    window.press("tab enter");
    assert!(window.has_requested(&SettingsRequest::RestoreShortcuts(Platform::Mac)));
}

#[gpui::test]
fn a_shortcut_without_default_keys_goes_back_to_none(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Keys, cx);
    let action = ShortcutAction::ShowLayouts;
    assert!(
        window
            .accessible("Button", "Show layouts: None. Change")
            .is_some()
    );
    let settings = Settings::default();
    let changed = change(action, ShortcutKeys::Changed(keys("Cmd+Shift+L")));
    window.use_settings(Settings {
        shortcuts: with_shortcut(settings.shortcuts.clone(), changed),
        ..settings
    });

    window.use_control("Reset this page", "enter");
    let question = "Reset this page? Show layouts to None. The shortcuts for Windows stay as they are. Undo brings everything back.";
    assert!(window.accessible("Alert", question).is_some());

    window.use_control("Reset Show layouts to None", "enter");
    window.assert_changed(&SettingChange::Shortcut(change(
        action,
        ShortcutKeys::Default,
    )));
}

#[gpui::test]
fn commands_that_were_only_in_menus_take_keys(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Keys, cx);

    for (action, label) in [
        (
            ShortcutAction::SplitRightInWorktree,
            "Split right in a new worktree",
        ),
        (
            ShortcutAction::SplitDownInWorktree,
            "Split down in a new worktree",
        ),
        (
            ShortcutAction::ClosePaneAndRemoveWorktree,
            "Close pane and remove worktree",
        ),
        (ShortcutAction::MovePaneToOwnTab, "Move to its own tab"),
        (ShortcutAction::NewWorktree, "New worktree"),
        (ShortcutAction::NewGroup, "New group"),
        (ShortcutAction::MoveTabToNewGroup, "Move to a new group"),
        (ShortcutAction::CleanUpWorktrees, "Clean up worktrees"),
    ] {
        window.use_control(&format!("{label}: None. Change"), "enter");
        window.press("cmd-shift-k");

        let new_keys = ShortcutKeys::Changed(keys("Cmd+Shift+K"));
        window.assert_changed(&SettingChange::Shortcut(change(action, new_keys)));
    }
}

#[gpui::test]
fn function_keys_can_be_kept_from_full_screen_programs(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Keys, cx);

    window.use_control("Full-screen programs get function keys", "space");

    window.assert_changed(&SettingChange::FullScreenFunctionKeys(false));
}

#[gpui::test]
fn the_search_finds_actions_and_keys(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Keys, cx);
    window.go_to_with_tab_key("Find an action or keys");

    window.press("z o o m");
    assert!(window.is_on_screen("keys-zoom"));
    assert!(!window.is_on_screen("keys-split_right"));

    window.press("backspace backspace backspace backspace c m d + d");
    assert!(window.is_on_screen("keys-split_right"));
    assert!(!window.is_on_screen("keys-zoom"));
}

#[gpui::test]
fn a_legacy_binding_does_not_show_up_on_the_keys_page(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Keys, cx);
    let mut settings = Settings::default();
    settings.shortcuts[Platform::Mac]
        .insert(ShortcutAction::DuplicatePane, Some(keys("Cmd+Option+D")));
    window.use_settings(settings);

    window.go_to_with_tab_key("Find an action or keys");
    window.press("d u p l i c a t e");

    assert!(window.is_on_screen(&row_button(ShortcutAction::DuplicateTab)));
    assert!(!window.is_on_screen(&row_button(ShortcutAction::DuplicatePane)));
    assert!(window.accessible("Button", "Reset this page").is_none());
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
