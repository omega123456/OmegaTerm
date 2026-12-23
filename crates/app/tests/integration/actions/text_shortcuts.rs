use std::sync::Arc;

use gpui::TestAppContext;
use omegaterm_app::application::events::{ApplicationEvent, PaneCommand, WantedPaneCommand};
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::input::KeyAction;
use omegaterm_engine::contract::requests::{PaneRequest, Request};
use omegaterm_engine::contract::settings::{
    LookSettings, SettingChange, Settings, SettingsRequest, ShortcutChange, ShortcutKeys,
};
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::{KeyCombination, ShortcutAction};
use omegaterm_engine::settings::shortcuts::with_shortcut;

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

#[gpui::test]
fn every_text_shortcut_works_on_a_mac(cx: &mut TestAppContext) {
    use_every_text_shortcut(Platform::Mac, cx);
}

#[gpui::test]
fn every_text_shortcut_works_on_windows(cx: &mut TestAppContext) {
    use_every_text_shortcut(Platform::Windows, cx);
}

fn use_every_text_shortcut(platform: Platform, cx: &mut TestAppContext) {
    let setup = SampleSetup {
        platform,
        ..SampleSetup::default()
    };
    let mut window = WindowTester::open(setup, cx);
    for (action, command) in [
        (ShortcutAction::Copy, PaneCommand::Copy),
        (ShortcutAction::Paste, PaneCommand::Paste),
        (ShortcutAction::Find, PaneCommand::Find),
    ] {
        window.press_shortcut(action);
        let pane = window.focused_pane();
        let wanted = ApplicationEvent::PaneCommandWanted(WantedPaneCommand { pane, command });
        assert!(window.events().contains(&wanted), "{action}");
    }
    let usual_size = LookSettings::default().font_size;
    window.press_shortcut(ShortcutAction::BiggerText);
    window.press_shortcut(ShortcutAction::SmallerText);
    assert!(asked_for_text_size(&window, usual_size + 1.0));
    assert!(asked_for_text_size(&window, usual_size - 1.0));
}

fn asked_for_text_size(window: &WindowTester<'_>, size: f64) -> bool {
    let change = SettingsRequest::Change(SettingChange::FontSize(size));
    window.has_sent(|request| *request == Request::Settings(change.clone()))
}

#[gpui::test]
fn a_changed_shortcut_works_at_once(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let keys = KeyCombination::read("Cmd+Shift+K", Platform::Mac).unwrap();
    let settings = Settings::default();
    let shortcuts = with_shortcut(
        settings.shortcuts.clone(),
        ShortcutChange {
            platform: Platform::Mac,
            action: ShortcutAction::NewTerminal,
            keys: ShortcutKeys::Changed(keys),
        },
    );
    window.receive(Event::SettingsChanged(Arc::new(Settings {
        shortcuts,
        ..settings
    })));

    window.press("cmd-t");
    let tabs_after_the_old_keys = window.tab_names().len();
    window.press("cmd-shift-k");

    assert_eq!(tabs_after_the_old_keys, 1);
    assert_eq!(window.tab_names().len(), 2);
}

fn has_typed(window: &WindowTester<'_>, text: &str) -> bool {
    window.has_sent(|request| match request {
        Request::Pane {
            request: PaneRequest::TypeText(typed),
            ..
        } => typed == text,
        Request::Pane {
            request: PaneRequest::PressKey(press),
            ..
        } => press.action == KeyAction::Press && press.produced_text.as_deref() == Some(text),
        _ => false,
    })
}

#[gpui::test]
fn in_a_pane_an_assigned_option_combination_acts_and_every_other_one_types(
    cx: &mut TestAppContext,
) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let split_with_option = ShortcutChange {
        platform: Platform::Mac,
        action: ShortcutAction::SplitRight,
        keys: ShortcutKeys::Changed(KeyCombination::read("Option+T", Platform::Mac).unwrap()),
    };
    let settings = Settings::default();
    window.receive(Event::SettingsChanged(Arc::new(Settings {
        shortcuts: with_shortcut(settings.shortcuts.clone(), split_with_option),
        ..settings
    })));

    window.press("alt-v->@");
    assert!(has_typed(&window, "@"));
    assert_eq!(window.shown_tab().splits.pane_ids().len(), 1);

    window.press("alt-t->†");
    assert_eq!(window.shown_tab().splits.pane_ids().len(), 2);
    assert!(!has_typed(&window, "†"));
}
