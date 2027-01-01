use std::sync::Arc;

use gpui::TestAppContext;
use omegaterm_app::application::events::ApplicationEvent;
use omegaterm_engine::contract::activity::{ExitStatus, PaneActivity};
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::input::{Key, KeyAction};
use omegaterm_engine::contract::requests::{PaneRequest, Request, SearchRequest};
use omegaterm_engine::contract::settings::{Settings, TerminalSettings};
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::{KeyCombination, ShortcutAction};
use omegaterm_engine::contract::snapshot::{MouseReporting, PaneSnapshot, ProgramModes};

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{agent_event, running_event, waiting_event};
use crate::support::window_tester::WindowTester;

const FULL_SCREEN: ProgramModes = ProgramModes {
    has_alternate_screen: true,
    ..USUAL_SCREEN
};
const USUAL_SCREEN: ProgramModes = ProgramModes {
    has_bracketed_paste: false,
    has_alternate_screen: false,
    mouse: MouseReporting::Off,
};

fn palette_on(platform: Platform, keys: &str) -> Settings {
    let keys = KeyCombination::read(keys, platform).unwrap();
    let mut settings = Settings::default();
    settings.shortcuts[platform].insert(ShortcutAction::CommandPalette, Some(keys));
    settings
}

fn window_on(platform: Platform, cx: &mut TestAppContext) -> WindowTester<'_> {
    let setup = SampleSetup {
        platform,
        ..SampleSetup::default()
    };
    WindowTester::open(setup, cx)
}

fn window_with_palette_on<'test>(keys: &str, cx: &'test mut TestAppContext) -> WindowTester<'test> {
    let mut window = window_on(Platform::Mac, cx);
    use_settings(&mut window, palette_on(Platform::Mac, keys));
    window
}

fn use_settings(window: &mut WindowTester<'_>, settings: Settings) {
    window.receive(Event::SettingsChanged(Arc::new(settings)));
}

fn show_screen(window: &mut WindowTester<'_>, modes: ProgramModes) {
    let snapshot = PaneSnapshot {
        modes,
        ..PaneSnapshot::default()
    };
    let pane = window.focused_pane();
    window.receive(Event::Pane {
        pane,
        event: PaneEvent::ScreenChanged(Arc::new(snapshot)),
    });
}

fn run_full_screen_program(window: &mut WindowTester<'_>) {
    let pane = window.focused_pane();
    window.receive(running_event(pane, "htop"));
    show_screen(window, FULL_SCREEN);
}

fn is_palette_open(window: &WindowTester<'_>) -> bool {
    window.application.read_with(window.cx, |application, _| {
        application.opened_palette().is_some()
    })
}

fn program_got_function_key(window: &WindowTester<'_>, number: u8) -> bool {
    window.has_sent(|request| {
        matches!(request,
            Request::Pane { request: PaneRequest::PressKey(press), .. }
                if press.key == Key::Function(number) && press.action == KeyAction::Press
        )
    })
}

fn check_that_the_program_gets(keys: &str, platform: Platform, cx: &mut TestAppContext) {
    let mut window = window_on(platform, cx);
    use_settings(&mut window, palette_on(platform, keys));
    run_full_screen_program(&mut window);

    window.press(&keys.to_lowercase().replace('+', "-"));

    assert!(program_got_function_key(&window, 4));
    assert!(!is_palette_open(&window));
}

fn check_that_the_palette_opens_with(keys: &str, cx: &mut TestAppContext) {
    let mut window = window_with_palette_on(keys, cx);
    run_full_screen_program(&mut window);

    window.press_shortcut(ShortcutAction::CommandPalette);

    assert!(is_palette_open(&window));
}

#[gpui::test]
fn a_full_screen_program_gets_a_function_key_on_a_mac(cx: &mut TestAppContext) {
    check_that_the_program_gets("F4", Platform::Mac, cx);
}

#[gpui::test]
fn a_full_screen_program_gets_a_function_key_on_windows(cx: &mut TestAppContext) {
    check_that_the_program_gets("F4", Platform::Windows, cx);
}

#[gpui::test]
fn a_full_screen_program_gets_a_function_key_with_shift(cx: &mut TestAppContext) {
    check_that_the_program_gets("Shift+F4", Platform::Mac, cx);
}

#[gpui::test]
fn a_function_key_with_control_stays_a_shortcut(cx: &mut TestAppContext) {
    check_that_the_palette_opens_with("Ctrl+F4", cx);
}

#[gpui::test]
fn a_function_key_with_option_stays_a_shortcut(cx: &mut TestAppContext) {
    check_that_the_palette_opens_with("Option+F4", cx);
}

#[gpui::test]
fn a_function_key_with_command_stays_a_shortcut(cx: &mut TestAppContext) {
    check_that_the_palette_opens_with("Cmd+F4", cx);
}

#[gpui::test]
fn other_keys_stay_shortcuts(cx: &mut TestAppContext) {
    check_that_the_palette_opens_with("Ctrl+Shift+P", cx);
}

#[gpui::test]
fn an_ordinary_command_leaves_function_keys_to_the_shortcuts(cx: &mut TestAppContext) {
    let mut window = window_with_palette_on("F4", cx);
    let pane = window.focused_pane();
    window.receive(running_event(pane, "sleep 30"));
    show_screen(&mut window, USUAL_SCREEN);

    window.press("f4");

    assert!(is_palette_open(&window));
}

#[gpui::test]
fn the_shortcut_is_back_at_the_prompt_even_if_the_program_left_its_screen_behind(
    cx: &mut TestAppContext,
) {
    let mut window = window_with_palette_on("F4", cx);
    run_full_screen_program(&mut window);
    let pane = window.focused_pane();
    window.receive(waiting_event(pane));

    window.press("f4");

    assert!(is_palette_open(&window));
}

#[gpui::test]
fn a_full_screen_agent_leaves_function_keys_to_the_shortcuts(cx: &mut TestAppContext) {
    let mut window = window_with_palette_on("F4", cx);
    run_full_screen_program(&mut window);
    let pane = window.focused_pane();
    window.receive(agent_event(pane, AgentStatus::Working));

    window.press("f4");

    assert!(is_palette_open(&window));
    assert!(!program_got_function_key(&window, 4));
}

#[gpui::test]
fn a_full_screen_program_gets_function_keys_again_after_the_agent_left(cx: &mut TestAppContext) {
    let mut window = window_with_palette_on("F4", cx);
    run_full_screen_program(&mut window);
    let pane = window.focused_pane();
    window.receive(agent_event(pane, AgentStatus::Working));
    window.receive(Event::Pane {
        pane,
        event: PaneEvent::AgentChanged(None),
    });

    window.press("f4");

    assert!(program_got_function_key(&window, 4));
    assert!(!is_palette_open(&window));
}

#[gpui::test]
fn the_shortcut_is_back_after_the_shell_ended(cx: &mut TestAppContext) {
    let mut window = window_with_palette_on("F4", cx);
    run_full_screen_program(&mut window);
    let pane = window.focused_pane();
    window.receive(Event::Pane {
        pane,
        event: PaneEvent::ActivityChanged(PaneActivity::Ended(ExitStatus::SUCCESS)),
    });

    window.press("f4");

    assert!(is_palette_open(&window));
}

#[gpui::test]
fn the_switch_keeps_function_keys_for_the_shortcuts(cx: &mut TestAppContext) {
    let mut window = window_on(Platform::Mac, cx);
    let settings = Settings {
        terminal: TerminalSettings {
            full_screen_function_keys: false,
            ..TerminalSettings::default()
        },
        ..palette_on(Platform::Mac, "F4")
    };
    use_settings(&mut window, settings);
    run_full_screen_program(&mut window);

    window.press("f4");

    assert!(is_palette_open(&window));
    assert!(!program_got_function_key(&window, 4));
}

#[gpui::test]
fn the_find_field_leaves_function_keys_to_the_shortcuts(cx: &mut TestAppContext) {
    let mut window = window_with_palette_on("F4", cx);
    run_full_screen_program(&mut window);
    window.press_shortcut(ShortcutAction::Find);
    assert!(window.has_keyboard_on("Find in this pane"));

    window.press("f4");

    assert!(is_palette_open(&window));
}

#[gpui::test]
fn the_find_keys_still_step_through_matches_in_a_full_screen_program(cx: &mut TestAppContext) {
    let mut window = window_on(Platform::Windows, cx);
    run_full_screen_program(&mut window);
    window.press_shortcut(ShortcutAction::Find);
    window.change(|_, cx| {
        cx.emit(ApplicationEvent::KeyboardWantedInPane);
    });
    assert!(window.has_keyboard_on("Terminal"));

    window.press("f3");

    assert!(window.has_sent(|request| {
        matches!(
            request,
            Request::Pane {
                request: PaneRequest::Search(SearchRequest::GoToNext),
                ..
            }
        )
    }));
    assert!(!program_got_function_key(&window, 3));
}
