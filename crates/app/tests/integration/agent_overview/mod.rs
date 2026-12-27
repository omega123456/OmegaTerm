mod navigation;
mod worktree_counts;

use std::sync::Arc;

use gpui::TestAppContext;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::{KeyCombination, ShortcutAction};

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::agent_event;
use crate::support::window_tester::WindowTester;

const BUTTON: &str = "agent-overview";
const CLOSE_BUTTON: &str = "close-agents";
const FILTER: &str = "Find an agent";
const LIST: &str = "agents-overview-list";

fn row_selector(pane: PaneId) -> String {
    format!("overview-pane-{pane}")
}

fn has_text(window: &mut WindowTester<'_>, text: &str) -> bool {
    window
        .accessible_elements()
        .iter()
        .any(|element| element.label() == text)
}

fn selected(window: &mut WindowTester<'_>, label: &str) -> bool {
    window
        .accessible("Button", label)
        .is_some_and(|row| *row.state("selected") == true)
}

#[gpui::test]
fn empty_and_no_matches_have_different_messages_and_can_be_closed(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let original = window.focused_pane();
    window.click(BUTTON);
    assert!(has_text(&mut window, "No agents yet"));
    assert!(!has_text(&mut window, FILTER));
    window.press("tab");
    assert!(window.has_keyboard_on("Close agents"));
    window.press("enter");
    assert!(!window.is_on_screen(LIST));
    assert!(window.has_keyboard_on("Terminal"));

    window.receive(agent_event(original, AgentStatus::NeedsYou));
    window.press_shortcut(ShortcutAction::AgentOverview);
    window.type_instead("rust");
    assert!(has_text(&mut window, "No agent matches “rust”"));
    assert!(window.has_keyboard_on(FILTER));
    window.press("enter");
    assert!(window.is_on_screen(LIST));

    window.press("escape");
    assert!(window.is_on_screen(LIST));
    assert!(window.is_on_screen(&row_selector(original)));
    assert!(window.has_keyboard_on(FILTER));

    window.type_instead("rust");
    window.click(CLOSE_BUTTON);
    assert!(!window.is_on_screen(LIST));
    assert!(window.has_keyboard_on("Terminal"));

    window.press_shortcut(ShortcutAction::AgentOverview);
    window.receive(Event::Pane {
        pane: original,
        event: PaneEvent::AgentChanged(None),
    });
    assert!(has_text(&mut window, "No agents yet"));
    assert!(!has_text(&mut window, FILTER));
    window.press("escape");
    assert!(!window.is_on_screen(LIST));
    assert_eq!(window.focused_pane(), original);
    assert!(window.has_keyboard_on("Terminal"));
}

#[gpui::test]
fn tooltip_and_toggle_follow_the_active_shortcut_even_in_the_icon_bar(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.change(Application::switch_tab_bar);
    assert!(
        window
            .accessible("Button", "Agents (Cmd+Shift+J)")
            .is_some()
    );

    let mut settings = Settings::default();
    let keys = KeyCombination::read("Cmd+Shift+K", Platform::Mac).unwrap();
    let shortcuts = &mut settings.shortcuts[Platform::Mac];
    shortcuts.insert(ShortcutAction::AgentOverview, Some(keys));
    shortcuts.insert(ShortcutAction::NewAgent, Some(keys));
    window.receive(Event::SettingsChanged(Arc::new(settings.clone())));

    assert!(
        window
            .accessible("Button", "Agents (Cmd+Shift+K)")
            .is_some()
    );
    window.press("cmd-shift-j");
    assert!(!window.is_on_screen(LIST));
    window.press("cmd-shift-k");
    assert!(window.is_on_screen(LIST));
    window.press("cmd-shift-k");
    assert!(!window.is_on_screen(LIST));
    assert!(window.has_keyboard_on("Terminal"));

    settings.shortcuts[Platform::Mac].insert(ShortcutAction::AgentOverview, None);
    window.receive(Event::SettingsChanged(Arc::new(settings)));
    assert!(window.accessible("Button", "Agents").is_some());
    window.press("cmd-shift-k");
    assert!(!window.is_on_screen(LIST));
    window.click(BUTTON);
    window.click(BUTTON);
    assert!(!window.is_on_screen(LIST));
}
