use gpui::{TestAppContext, px};
use omegaterm_app::application::events::MenuKind;
use omegaterm_engine::contract::remote::ServerSplit;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::{KeyCombination, ShortcutAction};

use crate::application::worktrees::support::note_of;
use crate::support::events_elsewhere::{log_in, split_event, window_on};
use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

const LONG_SERVER: &str = "build-machine-7.internal.example.com";
const NEEDS_A_SPLIT_TO_A_SERVER: &str = "Needs a pane whose usual split logs in to a server";
const NO_ROOM: &str = "There is no room for another pane";
const SPLITS_HERE: [ShortcutAction; 2] = [
    ShortcutAction::SplitRightHere,
    ShortcutAction::SplitDownHere,
];
const WORKTREE_SPLITS: [ShortcutAction; 2] = [
    ShortcutAction::SplitRightInWorktree,
    ShortcutAction::SplitDownInWorktree,
];
const WIDEST_MENU: f32 = 288.0;

fn open_pane_menu(window: &mut WindowTester<'_>) -> Vec<String> {
    window.open_menu(MenuKind::Pane(window.focused_pane()));
    let elements = window.accessible_elements().into_iter();
    elements
        .filter(|element| element.role() == "MenuItem")
        .map(|element| element.label().to_owned())
        .collect()
}

fn count_of_buttons(label: &str, window: &mut WindowTester<'_>) -> usize {
    let elements = window.accessible_elements().into_iter();
    elements
        .filter(|element| element.role() == "Button" && element.label() == label)
        .count()
}

#[gpui::test]
fn the_buttons_of_the_header_and_the_title_bar_name_the_server(cx: &mut TestAppContext) {
    let mut window = window_on("web1", cx);
    let pane = window.focused_pane();
    window.split_to_the_right();
    window.change(|application, cx| application.focus_pane(pane, cx));

    assert_eq!(
        count_of_buttons("Split right on web1 (Cmd+D)", &mut window),
        2
    );
    assert_eq!(
        count_of_buttons("Split down on web1 (Cmd+Shift+D)", &mut window),
        2
    );
    assert_eq!(count_of_buttons("Split right (Cmd+D)", &mut window), 1);

    window.receive(split_event(pane, Some(ServerSplit::NotRepeatable)));
    assert_eq!(count_of_buttons("Split right (Cmd+D)", &mut window), 3);
    window.receive(split_event(pane, None));
    assert_eq!(count_of_buttons("Split right (Cmd+D)", &mut window), 3);
}

#[gpui::test]
fn the_pane_menu_offers_splits_here_in_place_of_those_in_a_worktree(cx: &mut TestAppContext) {
    let mut here = WindowTester::open(SampleSetup::default(), cx);
    let items_here = open_pane_menu(&mut here);
    let mut on_a_server = window_on("web1", cx);
    let items_on_a_server = open_pane_menu(&mut on_a_server);

    let expected: Vec<String> = items_here
        .iter()
        .map(|label| match label.as_str() {
            "Split right" => "Split right on web1".into(),
            "Split down" => "Split down on web1".into(),
            "Split right in a new worktree" => "Split right on this computer".into(),
            "Split down in a new worktree" => "Split down on this computer".into(),
            other => other.into(),
        })
        .collect();
    assert_ne!(items_here, expected);
    assert_eq!(items_on_a_server, expected);
}

#[gpui::test]
fn the_pane_menu_stays_as_it_is_when_the_login_can_not_be_repeated(cx: &mut TestAppContext) {
    let mut window = window_on("web1", cx);
    let pane = window.focused_pane();
    window.receive(split_event(pane, Some(ServerSplit::NotRepeatable)));

    let items = open_pane_menu(&mut window);

    assert!(items.contains(&"Split right".into()));
    for action in WORKTREE_SPLITS {
        assert!(items.contains(&action.label().into()), "{action}");
    }
    for action in SPLITS_HERE {
        assert!(!items.contains(&action.label().into()), "{action}");
    }
}

#[gpui::test]
fn a_long_server_name_keeps_the_keys_inside_the_menu(cx: &mut TestAppContext) {
    let server = LONG_SERVER.repeat(4);
    let mut window = window_on(&server, cx);
    open_pane_menu(&mut window);

    for (name, keys) in [("Split right", "Cmd+D"), ("Split down", "Cmd+Shift+D")] {
        let label = format!("{name} on {server}");
        let item = window.place_of(&format!("menu item: {label}"));
        let keys = window.place_of(&format!("{label}: {keys}"));
        assert!(item.size.width <= px(WIDEST_MENU), "{item:?}");
        assert!(keys.right() <= item.right(), "{keys:?} in {item:?}");
        assert!(window.is_on_screen(&format!("whole name: {label}")));
    }
}

fn window_with_keys(cx: &mut TestAppContext) -> WindowTester<'_> {
    let platform = Platform::Mac;
    let mut settings = Settings::default();
    for (action, keys) in SPLITS_HERE.into_iter().zip(["Option+1", "Option+2"]) {
        settings.shortcuts[platform].insert(action, KeyCombination::read(keys, platform));
    }
    let setup = SampleSetup {
        platform,
        settings,
        ..SampleSetup::default()
    };
    WindowTester::open(setup, cx)
}

#[gpui::test]
fn a_refused_split_on_this_computer_says_why(cx: &mut TestAppContext) {
    let mut window = window_with_keys(cx);
    let before = window.workspace();
    for action in SPLITS_HERE {
        window.press_shortcut(action);
        assert_eq!(note_of(&window).as_deref(), Some(NEEDS_A_SPLIT_TO_A_SERVER));
        assert_eq!(window.workspace(), before);
    }

    log_in(&mut window, "web1");
    window.press_shortcut(ShortcutAction::SplitRightHere);
    assert_eq!(window.shown_tab().splits.pane_ids().len(), 2);
}

#[gpui::test]
fn a_split_on_this_computer_without_room_says_so(cx: &mut TestAppContext) {
    let mut window = window_with_keys(cx);
    window.split_to_the_right();
    window.split_to_the_right();
    log_in(&mut window, "web1");
    let before = window.workspace();

    window.press_shortcut(ShortcutAction::SplitRightHere);

    assert_eq!(note_of(&window).as_deref(), Some(NO_ROOM));
    assert_eq!(window.workspace(), before);
}
