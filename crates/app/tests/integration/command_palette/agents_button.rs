use std::sync::Arc;

use gpui::TestAppContext;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::{KeyCombination, ShortcutAction};

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::agent_event;
use crate::support::window_tester::WindowTester;

use super::support::{
    PALETTE, SEARCH, chosen_filter, has_text, names, open_palette, search_and_choose,
};

const BUTTON: &str = "agent-overview";
const CLOSE_BUTTON: &str = "close-command-palette";
const BUTTON_LABEL: &str = "Agents (Cmd+Shift+J)";

fn is_expanded(window: &mut WindowTester<'_>) -> bool {
    let button = window.accessible("Button", BUTTON_LABEL).unwrap();
    *button.state("expanded") == true
}

#[gpui::test]
fn empty_and_no_matches_have_different_messages_and_can_be_closed(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let original = window.focused_pane();
    window.click(BUTTON);
    assert!(has_text("No agents yet", &mut window));
    window.press("enter");
    assert!(window.is_on_screen(PALETTE));
    window.press("escape");
    assert!(!window.is_on_screen(PALETTE));
    assert!(window.has_keyboard_on("Terminal"));

    window.receive(agent_event(original, AgentStatus::NeedsYou));
    window.press_shortcut(ShortcutAction::AgentOverview);
    window.type_instead("rust");
    assert!(has_text("Nothing matches “rust”", &mut window));
    assert!(window.has_keyboard_on(SEARCH));
    window.press("enter");
    assert!(window.is_on_screen(PALETTE));

    window.press("escape");
    assert!(window.is_on_screen(PALETTE));
    assert_eq!(names(&mut window), ["Editing the tab bar"]);

    window.type_instead("rust");
    window.click(CLOSE_BUTTON);
    assert!(!window.is_on_screen(PALETTE));
    assert!(window.has_keyboard_on("Terminal"));

    window.press_shortcut(ShortcutAction::AgentOverview);
    window.receive(Event::Pane {
        pane: original,
        event: PaneEvent::AgentChanged(None),
    });
    assert!(has_text("No agents yet", &mut window));
    window.press("escape");
    assert!(!window.is_on_screen(PALETTE));
    assert_eq!(window.focused_pane(), original);
}

#[gpui::test]
fn tooltip_and_toggle_follow_the_active_shortcut_even_in_the_icon_bar(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.change(Application::switch_tab_bar);
    assert!(window.accessible("Button", BUTTON_LABEL).is_some());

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
    assert!(!window.is_on_screen(PALETTE));
    window.press("cmd-shift-k");
    assert!(window.is_on_screen(PALETTE));
    window.press("cmd-shift-k");
    assert!(!window.is_on_screen(PALETTE));
    assert!(window.has_keyboard_on("Terminal"));

    settings.shortcuts[Platform::Mac].insert(ShortcutAction::AgentOverview, None);
    window.receive(Event::SettingsChanged(Arc::new(settings)));
    assert!(window.accessible("Button", "Agents").is_some());
    window.press("cmd-shift-k");
    assert!(!window.is_on_screen(PALETTE));
    window.click(BUTTON);
    window.click(BUTTON);
    assert!(!window.is_on_screen(PALETTE));
}

#[gpui::test]
fn the_shortcut_shows_the_agents_in_an_open_palette_then_closes_it(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    open_palette(&mut window);
    assert_eq!(chosen_filter(&mut window), "All");
    assert!(!is_expanded(&mut window));

    window.press_shortcut(ShortcutAction::AgentOverview);
    assert_eq!(chosen_filter(&mut window), "Agents");
    assert!(is_expanded(&mut window));
    window.press("tab");
    assert!(!is_expanded(&mut window));

    window.press_shortcut(ShortcutAction::AgentOverview);
    assert_eq!(chosen_filter(&mut window), "Agents");
    window.press_shortcut(ShortcutAction::AgentOverview);
    assert!(!window.is_on_screen(PALETTE));
    assert!(!is_expanded(&mut window));
    assert!(window.has_keyboard_on("Terminal"));
}

#[gpui::test]
fn the_agent_overview_row_shows_the_agents_with_an_empty_search(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    window.receive(agent_event(pane, AgentStatus::Working));
    open_palette(&mut window);

    search_and_choose("Agent overview", &mut window);

    assert_eq!(chosen_filter(&mut window), "Agents");
    assert_eq!(names(&mut window), ["Editing the tab bar"]);
    assert_eq!(window.focused_pane(), pane);
}
