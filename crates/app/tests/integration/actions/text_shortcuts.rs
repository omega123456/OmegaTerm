use std::sync::Arc;
use std::time::Duration;

use gpui::{TestAppContext, point, px};
use omegaterm_app::actions::ClipboardInspection;
use omegaterm_app::application::events::{ApplicationEvent, PaneCommand, WantedPaneCommand};
use omegaterm_app::application::questions::PastedLines;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::input::{Key, KeyAction, NamedKey};
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::requests::{PaneRequest, Request, ScrollMove, SearchRequest};
use omegaterm_engine::contract::settings::{
    LookSettings, SettingChange, Settings, SettingsRequest, ShortcutChange, ShortcutKeys,
};
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::{KeyCombination, ShortcutAction};
use omegaterm_engine::contract::snapshot::{PaneSnapshot, ScrollPosition};
use omegaterm_engine::settings::shortcuts::with_shortcut;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::running_event;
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
        (ShortcutAction::FindNext, PaneCommand::FindNext),
        (ShortcutAction::FindPrevious, PaneCommand::FindPrevious),
        (ShortcutAction::ScrollToBottom, PaneCommand::ScrollToBottom),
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

fn forbid_clipboard_inspection(window: &mut WindowTester<'_>) {
    window.cx.update(|_, cx| {
        cx.set_global(ClipboardInspection {
            formats: Box::new(|| panic!("Ctrl+V must not inspect clipboard formats here")),
            change_count: Box::new(|| panic!("Ctrl+V must not read the clipboard counter here")),
        });
    });
}

fn check_control_v_focus_rules(platform: Platform, cx: &mut TestAppContext) {
    let mut window = WindowTester::open(
        SampleSetup {
            platform,
            ..SampleSetup::default()
        },
        cx,
    );
    forbid_clipboard_inspection(&mut window);
    window.press_shortcut(ShortcutAction::Find);
    assert!(window.has_keyboard_on("Find in this pane"));
    window.press("ctrl-v");

    let pane = window.focused_pane();
    window.receive(running_event(pane, "cat"));
    window.change(|application, cx| {
        application.ask_before_pasting(
            PastedLines {
                pane,
                text: "first\nsecond".into(),
            },
            cx,
        );
    });
    assert!(
        window
            .accessible("AlertDialog", "Paste 2 lines into cat?")
            .is_some()
    );
    window.press("ctrl-v");

    assert!(!window.has_sent(|request| matches!(
        request,
        Request::Pane {
            request: PaneRequest::Paste(_),
            ..
        }
    )));
}

#[gpui::test]
fn control_v_skips_text_fields_and_dialogs_on_mac(cx: &mut TestAppContext) {
    check_control_v_focus_rules(Platform::Mac, cx);
}

#[gpui::test]
fn control_v_skips_text_fields_and_dialogs_on_windows(cx: &mut TestAppContext) {
    check_control_v_focus_rules(Platform::Windows, cx);
}

fn check_control_v_shortcut_precedence(platform: Platform, cx: &mut TestAppContext) {
    let mut window = WindowTester::open(
        SampleSetup {
            platform,
            ..SampleSetup::default()
        },
        cx,
    );
    forbid_clipboard_inspection(&mut window);
    let mut settings = Settings::default();
    settings.shortcuts[platform].insert(ShortcutAction::Paste, None);
    window.receive(Event::SettingsChanged(Arc::new(settings)));
    window.press("ctrl-v");
    assert!(window.has_sent(|request| matches!(request,
        Request::Pane { request: PaneRequest::PressKey(press), .. }
            if press.key == Key::Character('v') && press.action == KeyAction::Press && press.modifiers.control
    )));

    let mut settings = Settings::default();
    let keys = KeyCombination::read("Ctrl+V", platform).unwrap();
    settings.shortcuts[platform].insert(ShortcutAction::SplitRight, Some(keys));
    window.receive(Event::SettingsChanged(Arc::new(settings)));
    window.press("ctrl-v");
    assert_eq!(window.shown_tab().splits.pane_ids().len(), 2);
}

#[gpui::test]
fn control_v_respects_shortcut_changes_on_mac(cx: &mut TestAppContext) {
    check_control_v_shortcut_precedence(Platform::Mac, cx);
}

#[gpui::test]
fn control_v_respects_shortcut_changes_on_windows(cx: &mut TestAppContext) {
    check_control_v_shortcut_precedence(Platform::Windows, cx);
}

#[gpui::test]
fn control_v_is_recorded_without_looking_at_the_clipboard(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    forbid_clipboard_inspection(&mut window);
    window.cx.update(|_, cx| cx.set_reduce_motion(true));
    window.change(|application, cx| application.open_settings(SettingsPage::Keys, cx));
    let action = ShortcutAction::SplitRight;
    window.click(&format!("keys-{action}"));
    window.press("ctrl-v");

    let platform = Platform::Mac;
    let keys = ShortcutKeys::Changed(KeyCombination::read("Ctrl+V", platform).unwrap());
    let change = SettingChange::Shortcut(ShortcutChange {
        platform,
        action,
        keys,
    });
    assert!(
        window.has_sent(
            |request| *request == Request::Settings(SettingsRequest::Change(change.clone()))
        )
    );
}

struct FindKeysOfPlatform {
    platform: Platform,
    next: &'static str,
    previous: &'static str,
    next_hint: &'static str,
    previous_hint: &'static str,
}

const MAC_FIND_KEYS: FindKeysOfPlatform = FindKeysOfPlatform {
    platform: Platform::Mac,
    next: "cmd-g",
    previous: "cmd-shift-g",
    next_hint: "Next match (Enter or Cmd+G)",
    previous_hint: "Previous match (Shift+Enter or Cmd+Shift+G)",
};
const WINDOWS_FIND_KEYS: FindKeysOfPlatform = FindKeysOfPlatform {
    platform: Platform::Windows,
    next: "f3",
    previous: "shift-f3",
    next_hint: "Next match (Enter or F3)",
    previous_hint: "Previous match (Shift+Enter or Shift+F3)",
};
const LONGER_THAN_A_TOOLTIP_WAITS: Duration = Duration::from_secs(1);
const BOTH_STEPS: [SearchRequest; 2] = [SearchRequest::GoToNext, SearchRequest::GoToPrevious];

fn window_on(platform: Platform, cx: &mut TestAppContext) -> WindowTester<'_> {
    let setup = SampleSetup {
        platform,
        ..SampleSetup::default()
    };
    WindowTester::open(setup, cx)
}

fn open_find_bar(window: &mut WindowTester<'_>) {
    window.press_shortcut(ShortcutAction::Find);
    assert!(window.has_keyboard_on("Find in this pane"));
}

fn use_find_keys(window: &mut WindowTester<'_>, platform: Platform, keys: Option<&str>) {
    let keys = keys.map(|text| KeyCombination::read(text, platform).unwrap());
    let mut settings = Settings::default();
    settings.shortcuts[platform].insert(ShortcutAction::FindNext, keys);
    settings.shortcuts[platform].insert(ShortcutAction::FindPrevious, None);
    window.receive(Event::SettingsChanged(Arc::new(settings)));
}

fn searches(window: &WindowTester<'_>) -> Vec<SearchRequest> {
    let requests = window.requests.all().into_iter();
    requests
        .filter_map(|request| match request {
            Request::Pane {
                request: PaneRequest::Search(search),
                ..
            } => Some(search),
            _ => None,
        })
        .collect()
}

fn has_pressed_in(window: &WindowTester<'_>, pane: PaneId, key: Key) -> bool {
    window.has_sent(|request| {
        matches!(request,
            Request::Pane { pane: pressed_in, request: PaneRequest::PressKey(press) }
                if *pressed_in == pane && press.key == key && press.action == KeyAction::Press
        )
    })
}

fn step_from_the_find_field_and_the_terminal(keys: &FindKeysOfPlatform, cx: &mut TestAppContext) {
    let mut window = window_on(keys.platform, cx);
    open_find_bar(&mut window);

    window.press(keys.next);
    window.press(keys.previous);
    assert_eq!(searches(&window), BOTH_STEPS);

    window.change(|_, cx| cx.emit(ApplicationEvent::KeyboardWantedInPane));
    assert!(window.has_keyboard_on("Terminal"));
    window.press(keys.next);
    window.press(keys.previous);
    assert_eq!(searches(&window), [BOTH_STEPS, BOTH_STEPS].concat());
}

#[gpui::test]
fn the_find_keys_step_through_matches_on_a_mac(cx: &mut TestAppContext) {
    step_from_the_find_field_and_the_terminal(&MAC_FIND_KEYS, cx);
}

#[gpui::test]
fn the_find_keys_step_through_matches_on_windows(cx: &mut TestAppContext) {
    step_from_the_find_field_and_the_terminal(&WINDOWS_FIND_KEYS, cx);
}

#[gpui::test]
fn without_a_find_bar_the_find_keys_reach_the_program(cx: &mut TestAppContext) {
    let mut window = window_on(Platform::Windows, cx);
    let pane = window.focused_pane();

    window.press("f3");

    assert!(has_pressed_in(&window, pane, Key::Function(3)));
    assert_eq!(searches(&window), []);
}

#[gpui::test]
fn a_find_bar_in_another_pane_leaves_the_find_keys_to_the_program(cx: &mut TestAppContext) {
    let mut window = window_on(Platform::Windows, cx);
    open_find_bar(&mut window);
    window.split_to_the_right();
    let pane = window.focused_pane();

    window.press("shift-f3");

    assert!(has_pressed_in(&window, pane, Key::Function(3)));
    assert_eq!(searches(&window), []);
}

#[gpui::test]
fn a_changed_find_key_steps_only_while_the_find_bar_is_open(cx: &mut TestAppContext) {
    let mut window = window_on(Platform::Mac, cx);
    let pane = window.focused_pane();
    use_find_keys(&mut window, Platform::Mac, Some("F4"));

    window.press("f4");
    assert!(has_pressed_in(&window, pane, Key::Function(4)));
    assert_eq!(searches(&window), []);

    open_find_bar(&mut window);
    window.press("cmd-g");
    assert_eq!(searches(&window), []);
    window.press("f4");
    assert_eq!(searches(&window), [SearchRequest::GoToNext]);
}

#[gpui::test]
fn enter_steps_through_matches_when_the_find_keys_are_switched_off(cx: &mut TestAppContext) {
    let mut window = window_on(Platform::Mac, cx);
    use_find_keys(&mut window, Platform::Mac, None);
    open_find_bar(&mut window);

    window.press("cmd-g cmd-shift-g");
    assert_eq!(searches(&window), []);
    window.press("enter shift-enter");

    assert_eq!(searches(&window), BOTH_STEPS);
}

fn check_that_an_own_choice_wins(keys: &FindKeysOfPlatform, cx: &mut TestAppContext) {
    let platform = keys.platform;
    let mut window = window_on(platform, cx);
    open_find_bar(&mut window);
    let next_keys = ShortcutAction::FindNext.default_keys(platform);
    let mut settings = Settings::default();
    settings.shortcuts[platform].insert(ShortcutAction::SplitRight, next_keys);
    window.receive(Event::SettingsChanged(Arc::new(settings)));

    window.press(keys.next);

    assert_eq!(window.shown_tab().splits.pane_ids().len(), 2);
    assert_eq!(searches(&window), []);
}

#[gpui::test]
fn an_own_choice_of_the_find_key_wins_on_a_mac(cx: &mut TestAppContext) {
    check_that_an_own_choice_wins(&MAC_FIND_KEYS, cx);
}

#[gpui::test]
fn an_own_choice_of_the_find_key_wins_on_windows(cx: &mut TestAppContext) {
    check_that_an_own_choice_wins(&WINDOWS_FIND_KEYS, cx);
}

#[gpui::test]
fn the_find_keys_do_nothing_behind_the_agents_in_the_palette(cx: &mut TestAppContext) {
    let mut window = window_on(Platform::Windows, cx);
    open_find_bar(&mut window);
    window.press_shortcut(ShortcutAction::AgentOverview);

    window.press("f3 shift-f3");

    assert_eq!(searches(&window), []);
}

fn shows_tooltip(window: &mut WindowTester<'_>, button: &str, hint: &str) -> bool {
    window.move_pointer_to(point(px(0.0), px(0.0)));
    let place = window.place_of(button).center();
    window.move_pointer_to(place);
    window.let_time_pass(LONGER_THAN_A_TOOLTIP_WAITS);
    let elements = window.accessible_elements();
    elements
        .iter()
        .any(|element| element.state("value") == hint)
}

fn check_button_hints(keys: &FindKeysOfPlatform, cx: &mut TestAppContext) {
    let mut window = window_on(keys.platform, cx);
    open_find_bar(&mut window);
    assert!(shows_tooltip(&mut window, "Next match", keys.next_hint));
    assert!(shows_tooltip(
        &mut window,
        "Previous match",
        keys.previous_hint
    ));

    use_find_keys(&mut window, keys.platform, None);

    assert!(shows_tooltip(
        &mut window,
        "Next match",
        "Next match (Enter)"
    ));
    assert!(shows_tooltip(
        &mut window,
        "Previous match",
        "Previous match (Shift+Enter)"
    ));
}

#[gpui::test]
fn the_find_buttons_name_the_keys_that_are_set_on_a_mac(cx: &mut TestAppContext) {
    check_button_hints(&MAC_FIND_KEYS, cx);
}

#[gpui::test]
fn the_find_buttons_name_the_keys_that_are_set_on_windows(cx: &mut TestAppContext) {
    check_button_hints(&WINDOWS_FIND_KEYS, cx);
}

fn scrolled_pane_event(pane: PaneId, lines_below: usize) -> Event {
    let snapshot = PaneSnapshot {
        scroll: ScrollPosition {
            total_lines: 200,
            lines_below,
        },
        ..PaneSnapshot::default()
    };
    Event::Pane {
        pane,
        event: PaneEvent::ScreenChanged(Arc::new(snapshot)),
    }
}

fn scroll_moves(window: &WindowTester<'_>) -> Vec<ScrollMove> {
    window
        .requests
        .all()
        .into_iter()
        .filter_map(|request| match request {
            Request::Pane {
                request: PaneRequest::Scroll(scroll),
                ..
            } => Some(scroll),
            _ => None,
        })
        .collect()
}

struct ScrollKeysOfPlatform {
    platform: Platform,
    keys: &'static str,
    hint: &'static str,
}

fn check_scroll_to_bottom_shortcut(keys: &ScrollKeysOfPlatform, cx: &mut TestAppContext) {
    let mut window = window_on(keys.platform, cx);
    window.cx.update(|_, cx| cx.set_reduce_motion(true));
    let pane = window.focused_pane();
    window.receive(scrolled_pane_event(pane, 15));
    assert!(shows_tooltip(&mut window, "scroll-to-bottom", keys.hint));

    window.press(keys.keys);
    assert_eq!(scroll_moves(&window), [ScrollMove::ToBottom]);

    let mut settings = Settings::default();
    settings.shortcuts[keys.platform].insert(ShortcutAction::ScrollToBottom, None);
    window.receive(Event::SettingsChanged(Arc::new(settings)));
    assert!(shows_tooltip(
        &mut window,
        "scroll-to-bottom",
        "Scroll to bottom"
    ));
}

#[gpui::test]
fn the_scroll_to_bottom_shortcut_and_tooltip_work_on_a_mac(cx: &mut TestAppContext) {
    check_scroll_to_bottom_shortcut(
        &ScrollKeysOfPlatform {
            platform: Platform::Mac,
            keys: "cmd-end",
            hint: "Scroll to bottom (Cmd+End)",
        },
        cx,
    );
}

#[gpui::test]
fn the_scroll_to_bottom_shortcut_and_tooltip_work_on_windows(cx: &mut TestAppContext) {
    check_scroll_to_bottom_shortcut(
        &ScrollKeysOfPlatform {
            platform: Platform::Windows,
            keys: "ctrl-shift-end",
            hint: "Scroll to bottom (Ctrl+Shift+End)",
        },
        cx,
    );
}

#[gpui::test]
fn the_scroll_to_bottom_shortcut_does_nothing_behind_the_palette(cx: &mut TestAppContext) {
    let mut window = window_on(Platform::Mac, cx);
    window.press_shortcut(ShortcutAction::CommandPalette);

    window.press("cmd-end");

    assert_eq!(scroll_moves(&window), []);
}

#[gpui::test]
fn the_scroll_to_bottom_button_appears_in_every_scrolled_pane_and_is_reached_by_tab(
    cx: &mut TestAppContext,
) {
    let mut window = window_on(Platform::Mac, cx);
    window.cx.update(|_, cx| cx.set_reduce_motion(true));
    let first_pane = window.focused_pane();
    window.split_to_the_right();
    let second_pane = window.focused_pane();
    window.receive(scrolled_pane_event(first_pane, 10));
    window.receive(scrolled_pane_event(second_pane, 5));

    let buttons: Vec<_> = window
        .accessible_elements()
        .into_iter()
        .filter(|element| element.role() == "Button" && element.label() == "Scroll to bottom")
        .collect();
    assert_eq!(buttons.len(), 2);

    window.press("tab");
    assert!(has_pressed_in(
        &window,
        second_pane,
        Key::Named(NamedKey::Tab)
    ));

    window.press("cmd-f6");
    window.go_to_with_tab_key("Scroll to bottom");
    window.press("enter");
    assert_eq!(scroll_moves(&window), [ScrollMove::ToBottom]);
    assert!(window.has_keyboard_on("Terminal"));
}
