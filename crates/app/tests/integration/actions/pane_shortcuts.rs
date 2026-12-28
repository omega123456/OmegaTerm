use gpui::TestAppContext;
use omegaterm_app::actions::{PaneShortcut, run_in_pane, run_shortcut};
use omegaterm_engine::contract::layout::{SplitDirection, SplitTree};
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::shells::{Platform, ShellId};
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
    window.press_shortcut(ShortcutAction::ClosePane);
    assert_eq!(window.shown_tab().splits.pane_ids().len(), 2);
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

#[gpui::test]
fn dispatching_a_retired_shortcut_does_not_open_a_pane_or_move_focus(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    window.split_to_the_right();
    let before = window.workspace();
    let requests = window.requests.all();

    for action in [ShortcutAction::DuplicatePane, ShortcutAction::NewAgent] {
        window.change(|application, cx| run_shortcut(application, action, cx));
        window
            .change(|application, cx| run_in_pane(application, PaneShortcut { pane, action }, cx));

        assert_eq!(window.workspace(), before);
        assert_eq!(window.requests.all(), requests);
    }
}

#[gpui::test]
fn the_pane_menu_splits_its_own_shell_and_has_no_duplicate(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.change(|application, cx| application.open_tab(&ShellId::Fish, cx));
    let source = window.focused_pane();
    window.split_to_the_right();

    window.click(&format!("pane-more-{source}"));
    assert!(window.is_menu_open("Pane"));
    assert!(window.accessible("MenuItem", "Duplicate").is_none());
    window.choose_in_menu("Split down");

    let fresh = window.focused_pane();
    assert_ne!(source, fresh);
    assert_eq!(window.shown_tab().splits.pane_ids().len(), 3);
    assert!(window.has_sent(|request| match request {
        Request::OpenPane { launch, .. } if launch.pane == fresh => launch.shell == ShellId::Fish,
        _ => false,
    }));
}

fn outer_direction(window: &WindowTester<'_>) -> SplitDirection {
    let SplitTree::Split(split) = window.shown_tab().splits else {
        panic!("the tab has only one pane");
    };
    split.direction
}
