use gpui::TestAppContext;
use omegaterm_engine::contract::layout::{SplitDirection, SplitTree};
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

#[gpui::test]
fn every_pane_shortcut_works_on_a_mac(cx: &mut TestAppContext) {
    use_every_pane_shortcut(Platform::Mac, cx);
}

#[gpui::test]
fn every_pane_shortcut_works_on_windows(cx: &mut TestAppContext) {
    use_every_pane_shortcut(Platform::Windows, cx);
}

fn use_every_pane_shortcut(platform: Platform, cx: &mut TestAppContext) {
    let setup = SampleSetup {
        platform,
        ..SampleSetup::default()
    };
    let mut window = WindowTester::open(setup, cx);
    split_in_both_directions(&mut window);
    move_the_keyboard(&mut window);
    move_the_dividers(&mut window);
    zoom_and_back(&mut window);
    duplicate_and_close(&mut window);
}

fn split_in_both_directions(window: &mut WindowTester<'_>) {
    window.press_shortcut(ShortcutAction::SplitRight);
    assert_eq!(outer_direction(window), SplitDirection::SideBySide);

    window.press_shortcut(ShortcutAction::SplitDown);
    assert_eq!(window.shown_tab().splits.pane_ids().len(), 3);
}

fn move_the_keyboard(window: &mut WindowTester<'_>) {
    let panes = window.shown_tab().splits.pane_ids();
    let steps = [
        (ShortcutAction::FocusUp, panes[1]),
        (ShortcutAction::FocusDown, panes[2]),
        (ShortcutAction::FocusLeft, panes[0]),
        (ShortcutAction::FocusRight, panes[1]),
    ];
    for (action, expected_pane) in steps {
        window.press_shortcut(action);
        assert_eq!(window.focused_pane(), expected_pane, "{action}");
    }
}

fn move_the_dividers(window: &mut WindowTester<'_>) {
    let start = window.shown_tab().splits;
    for (there, back) in [
        (ShortcutAction::ResizeLeft, ShortcutAction::ResizeRight),
        (ShortcutAction::ResizeUp, ShortcutAction::ResizeDown),
    ] {
        window.press_shortcut(there);
        assert!(
            !window.shown_tab().splits.has_same_layout_as(&start),
            "{there}"
        );
        window.press_shortcut(back);
    }
    window.press_shortcut(ShortcutAction::ResizeLeft);
    window.press_shortcut(ShortcutAction::EqualPanes);
    let equal = window.shown_tab().splits;
    assert!(equal.has_same_layout_as(&equal.with_equal_panes()));
}

fn zoom_and_back(window: &mut WindowTester<'_>) {
    let pane = window.focused_pane();
    window.press_shortcut(ShortcutAction::Zoom);
    assert_eq!(window.shown_tab().zoomed_pane, Some(pane));
    window.press_shortcut(ShortcutAction::Zoom);
    assert_eq!(window.shown_tab().zoomed_pane, None);
}

fn duplicate_and_close(window: &mut WindowTester<'_>) {
    window.press_shortcut(ShortcutAction::DuplicatePane);
    assert_eq!(window.shown_tab().splits.pane_ids().len(), 4);
    window.press_shortcut(ShortcutAction::ClosePane);
    assert_eq!(window.shown_tab().splits.pane_ids().len(), 3);
}

fn outer_direction(window: &WindowTester<'_>) -> SplitDirection {
    let SplitTree::Split(split) = window.shown_tab().splits else {
        panic!("the tab has only one pane");
    };
    split.direction
}
