use gpui::TestAppContext;
use omegaterm_engine::contract::layout::TabBarMode;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

#[gpui::test]
fn every_tab_shortcut_works_on_a_mac(cx: &mut TestAppContext) {
    use_every_tab_shortcut(Platform::Mac, cx);
}

#[gpui::test]
fn every_tab_shortcut_works_on_windows(cx: &mut TestAppContext) {
    use_every_tab_shortcut(Platform::Windows, cx);
}

fn use_every_tab_shortcut(platform: Platform, cx: &mut TestAppContext) {
    let setup = SampleSetup {
        platform,
        ..SampleSetup::default()
    };
    let mut window = WindowTester::open(setup, cx);
    rename(&mut window, "first");
    open_and_duplicate(&mut window);
    walk_through_tabs(&mut window);
    close_and_reopen(&mut window);
    open_an_agent(&mut window);
    shrink_the_tab_bar(&mut window);
}

fn rename(window: &mut WindowTester<'_>, name: &str) {
    window.press_shortcut(ShortcutAction::RenameTab);
    window.cx.simulate_input(name);
    window.press("enter");
    assert_eq!(window.shown_tab().name, name);
}

fn open_and_duplicate(window: &mut WindowTester<'_>) {
    window.press_shortcut(ShortcutAction::NewTerminal);
    rename(window, "second");
    window.press_shortcut(ShortcutAction::DuplicateTab);
    assert_eq!(window.tab_names(), ["first", "second", "second copy"]);
    assert_eq!(window.shown_tab().name, "second copy");
}

fn walk_through_tabs(window: &mut WindowTester<'_>) {
    window.press_shortcut(ShortcutAction::PreviousTab);
    assert_eq!(window.shown_tab().name, "second");
    window.press_shortcut(ShortcutAction::NextTab);
    assert_eq!(window.shown_tab().name, "second copy");
    window.press_shortcut(ShortcutAction::NextTab);
    assert_eq!(window.shown_tab().name, "first");
}

fn close_and_reopen(window: &mut WindowTester<'_>) {
    window.press_shortcut(ShortcutAction::CloseTab);
    assert_eq!(window.tab_names(), ["second", "second copy"]);
    window.press_shortcut(ShortcutAction::ReopenClosed);
    assert_eq!(window.tab_names(), ["first", "second", "second copy"]);
}

fn open_an_agent(window: &mut WindowTester<'_>) {
    window.press_shortcut(ShortcutAction::NewAgent);
    let pane = window.focused_pane();
    assert!(window.has_sent(|request| matches!(
        request,
        Request::OpenPane { launch, .. }
            if launch.pane == pane && launch.first_command.as_deref() == Some("claude")
    )));
}

fn shrink_the_tab_bar(window: &mut WindowTester<'_>) {
    window.press_shortcut(ShortcutAction::Sidebar);
    assert_eq!(window.workspace().layout().tab_bar.mode, TabBarMode::Icons);
    window.press_shortcut(ShortcutAction::Sidebar);
    assert_eq!(window.workspace().layout().tab_bar.mode, TabBarMode::Open);
}
