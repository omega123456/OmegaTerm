use gpui::{TestAppContext, point, px};
use omegaterm_app::application::events::{ApplicationEvent, MenuKind, WantedMenu};
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::input::KeyAction;
use omegaterm_engine::contract::layout::{SplitDirection, SplitTree, Tab};
use omegaterm_engine::contract::requests::{PaneRequest, Request};
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::{KeyCombination, ShortcutAction};
use omegaterm_engine::contract::worktrees::{WorktreeOverview, WorktreeRequest, WorktreeState};

use crate::application::worktrees::support::{
    answer_with, check_shows, clean, finish_creation, note_of, overview, wanted_removal,
};
use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{agent_event, running_event};
use crate::support::window_tester::WindowTester;
use crate::support::worktrees::{
    agent_place_event, main_checkout, place_in_worktree, repository_event, worktree_event,
    worktree_folder,
};

const WORKTREE: &str = "quiet-otter";
const NEEDS_A_REPOSITORY: &str = "Needs a local git repository";
const NO_ROOM: &str = "There is no room for another pane";
const COUNT_OF_MAKING_AND_LISTING: usize = 4;
const MENU_COMMANDS: [MenuCommand; 8] = [
    MenuCommand {
        action: ShortcutAction::NewWorktree,
        menu: MenuPlace::NewTab,
        keys: "Alt+1",
    },
    MenuCommand {
        action: ShortcutAction::SplitRightInWorktree,
        menu: MenuPlace::Pane,
        keys: "Alt+2",
    },
    MenuCommand {
        action: ShortcutAction::SplitDownInWorktree,
        menu: MenuPlace::Pane,
        keys: "Alt+3",
    },
    MenuCommand {
        action: ShortcutAction::CleanUpWorktrees,
        menu: MenuPlace::NewTab,
        keys: "Alt+4",
    },
    MenuCommand {
        action: ShortcutAction::ClosePaneAndRemoveWorktree,
        menu: MenuPlace::Pane,
        keys: "Alt+5",
    },
    MenuCommand {
        action: ShortcutAction::MovePaneToOwnTab,
        menu: MenuPlace::Pane,
        keys: "Alt+6",
    },
    MenuCommand {
        action: ShortcutAction::NewGroup,
        menu: MenuPlace::NewTab,
        keys: "Alt+7",
    },
    MenuCommand {
        action: ShortcutAction::MoveTabToNewGroup,
        menu: MenuPlace::Tab,
        keys: "Alt+8",
    },
];

#[derive(Clone, Copy)]
enum MenuPlace {
    NewTab,
    Tab,
    Pane,
}

struct MenuCommand {
    action: ShortcutAction,
    menu: MenuPlace,
    keys: &'static str,
}

#[derive(Debug, PartialEq)]
struct Outcome {
    worktree_requests: Vec<WorktreeRequest>,
    panes_of_tabs: Vec<usize>,
    group_count: usize,
    is_shown_tab_in_a_group: bool,
}

impl MenuCommand {
    fn keys_text(&self, platform: Platform) -> String {
        let keys = KeyCombination::read(self.keys, Platform::Windows).unwrap();
        keys.text(platform)
    }

    fn selector_with_keys(&self, platform: Platform) -> String {
        format!("{}: {}", self.action.label(), self.keys_text(platform))
    }
}

fn settings_with_keys(platform: Platform) -> Settings {
    let mut settings = Settings::default();
    for command in &MENU_COMMANDS {
        let keys = KeyCombination::read(command.keys, Platform::Windows);
        settings.shortcuts[platform].insert(command.action, keys);
    }
    settings
}

fn window_on(platform: Platform, cx: &mut TestAppContext) -> WindowTester<'_> {
    let setup = SampleSetup {
        platform,
        settings: settings_with_keys(platform),
        ..SampleSetup::default()
    };
    WindowTester::open(setup, cx)
}

fn window_in_a_worktree(platform: Platform, cx: &mut TestAppContext) -> WindowTester<'_> {
    let mut window = window_on(platform, cx);
    let pane = window.focused_pane();
    window.receive(worktree_event(pane, WORKTREE));
    window
}

fn window_with_two_panes(platform: Platform, cx: &mut TestAppContext) -> WindowTester<'_> {
    let mut window = window_in_a_worktree(platform, cx);
    window.split_to_the_right();
    let pane = window.focused_pane();
    window.receive(worktree_event(pane, WORKTREE));
    window
}

fn open_menu(menu: MenuPlace, window: &mut WindowTester<'_>) {
    let tab = window.shown_tab();
    let kind = match menu {
        MenuPlace::NewTab => MenuKind::NewTab,
        MenuPlace::Tab => MenuKind::Tab(tab.id),
        MenuPlace::Pane => MenuKind::Pane(tab.focused_pane),
    };
    let position = point(px(0.0), px(0.0));
    window.change(|_, cx| {
        cx.emit(ApplicationEvent::MenuWanted(WantedMenu { kind, position }));
    });
}

fn press_keys(command: &MenuCommand, window: &mut WindowTester<'_>) {
    window.press_shortcut(command.action);
}

fn choose_menu_item(command: &MenuCommand, window: &mut WindowTester<'_>) {
    open_menu(command.menu, window);
    window.choose_in_menu(command.action.label());
}

fn worktree_requests(window: &WindowTester<'_>) -> Vec<WorktreeRequest> {
    let requests = window.requests.all().into_iter();
    requests
        .filter_map(|request| match request {
            Request::Worktrees(request) => Some(request),
            _ => None,
        })
        .collect()
}

fn outcome_in(window: &WindowTester<'_>) -> Outcome {
    let workspace = window.workspace();
    let tabs = workspace.tabs_in_shown_order().into_iter();
    Outcome {
        worktree_requests: worktree_requests(window),
        panes_of_tabs: tabs.map(|tab| tab.splits.pane_ids().len()).collect(),
        group_count: workspace.layout().groups.len(),
        is_shown_tab_in_a_group: window.shown_tab().group.is_some(),
    }
}

fn commands_that_make_or_list_worktrees() -> &'static [MenuCommand] {
    &MENU_COMMANDS[..COUNT_OF_MAKING_AND_LISTING]
}

fn commands_about_panes_and_groups() -> &'static [MenuCommand] {
    &MENU_COMMANDS[COUNT_OF_MAKING_AND_LISTING..]
}

fn assert_same_as_in_the_menu(
    commands: &[MenuCommand],
    platform: Platform,
    cx: &mut TestAppContext,
) {
    for command in commands {
        let mut with_keys = window_with_two_panes(platform, cx);
        let before = outcome_in(&with_keys);
        press_keys(command, &mut with_keys);
        let outcome = outcome_in(&with_keys);

        let mut with_menu = window_with_two_panes(platform, cx);
        choose_menu_item(command, &mut with_menu);

        assert_ne!(outcome, before, "{}", command.action);
        assert_eq!(outcome, outcome_in(&with_menu), "{}", command.action);
        assert!(outcome.worktree_requests.len() <= 1);
        assert!(outcome.group_count <= 1);
    }
}

#[gpui::test]
fn shortcuts_for_worktrees_do_the_same_as_the_menus_on_a_mac(cx: &mut TestAppContext) {
    assert_same_as_in_the_menu(commands_that_make_or_list_worktrees(), Platform::Mac, cx);
}

#[gpui::test]
fn shortcuts_for_worktrees_do_the_same_as_the_menus_on_windows(cx: &mut TestAppContext) {
    assert_same_as_in_the_menu(
        commands_that_make_or_list_worktrees(),
        Platform::Windows,
        cx,
    );
}

#[gpui::test]
fn shortcuts_for_panes_and_groups_do_the_same_as_the_menus_on_a_mac(cx: &mut TestAppContext) {
    assert_same_as_in_the_menu(commands_about_panes_and_groups(), Platform::Mac, cx);
}

#[gpui::test]
fn shortcuts_for_panes_and_groups_do_the_same_as_the_menus_on_windows(cx: &mut TestAppContext) {
    assert_same_as_in_the_menu(commands_about_panes_and_groups(), Platform::Windows, cx);
}

fn make_worktree_with(action: ShortcutAction, cx: &mut TestAppContext) -> Vec<Tab> {
    let mut window = window_in_a_worktree(Platform::Mac, cx);
    window.press_shortcut(action);
    let place = place_in_worktree(WORKTREE);
    answer_with(
        &mut window,
        WorktreeOverview {
            place,
            ..overview()
        },
    );
    assert!(window.is_on_screen("worktree-branch"));
    window.press("enter");
    finish_creation(&mut window, worktree_folder("fresh"));
    window.workspace().layout().tabs.clone()
}

fn split_direction(tab: &Tab) -> Option<SplitDirection> {
    match &tab.splits {
        SplitTree::Split(split) => Some(split.direction),
        SplitTree::Pane(_) => None,
    }
}

#[gpui::test]
fn a_new_worktree_opens_where_its_shortcut_says(cx: &mut TestAppContext) {
    let tabs = make_worktree_with(ShortcutAction::NewWorktree, cx);
    assert_eq!(tabs.len(), 2);

    for (action, direction) in [
        (
            ShortcutAction::SplitRightInWorktree,
            SplitDirection::SideBySide,
        ),
        (ShortcutAction::SplitDownInWorktree, SplitDirection::Stacked),
    ] {
        let tabs = make_worktree_with(action, cx);
        assert_eq!(tabs.len(), 1);
        assert_eq!(split_direction(&tabs[0]), Some(direction));
    }
}

#[gpui::test]
fn removing_with_a_shortcut_still_asks_first(cx: &mut TestAppContext) {
    let mut window = window_in_a_worktree(Platform::Mac, cx);
    let before = window.workspace();
    let remove = ShortcutAction::ClosePaneAndRemoveWorktree;

    window.press_shortcut(remove);
    check_shows(&mut window, WORKTREE, WorktreeState::Checked(clean()));
    let title = "Remove \"quiet-otter\"?";
    assert!(window.accessible("AlertDialog", title).is_some());
    window.press_shortcut(remove);

    assert_eq!(worktree_requests(&window).len(), 1);
    assert_eq!(wanted_removal(&window), None);
    assert_eq!(window.workspace(), before);
    window.click("Remove worktree");
    assert!(wanted_removal(&window).is_some());
}

fn assert_refused(action: ShortcutAction, reason: &str, window: &mut WindowTester<'_>) {
    let before = outcome_in(window);
    window.press_shortcut(action);
    assert_eq!(note_of(window).as_deref(), Some(reason), "{action}");
    assert!(window.accessible("Status", reason).is_some());
    assert_eq!(outcome_in(window), before, "{action}");
}

#[gpui::test]
fn a_shortcut_that_can_not_be_used_says_why(cx: &mut TestAppContext) {
    let mut window = window_on(Platform::Mac, cx);
    for (action, reason) in [
        (ShortcutAction::NewWorktree, NEEDS_A_REPOSITORY),
        (ShortcutAction::SplitRightInWorktree, NEEDS_A_REPOSITORY),
        (ShortcutAction::SplitDownInWorktree, NEEDS_A_REPOSITORY),
        (
            ShortcutAction::CleanUpWorktrees,
            "Needs an open pane in a local git repository",
        ),
        (
            ShortcutAction::ClosePaneAndRemoveWorktree,
            "Needs a pane in a worktree",
        ),
        (
            ShortcutAction::MovePaneToOwnTab,
            "Needs a tab with several panes",
        ),
    ] {
        assert_refused(action, reason, &mut window);
    }
}

#[gpui::test]
fn the_main_checkout_is_not_a_worktree_to_remove(cx: &mut TestAppContext) {
    let mut window = window_on(Platform::Mac, cx);
    let pane = window.focused_pane();
    window.receive(repository_event(pane, main_checkout()));

    let remove = ShortcutAction::ClosePaneAndRemoveWorktree;
    assert_refused(remove, "Needs a pane in a worktree", &mut window);
    open_menu(MenuPlace::Pane, &mut window);
    assert!(window.accessible("MenuItem", remove.label()).is_none());
}

#[gpui::test]
fn a_worktree_split_without_room_says_so(cx: &mut TestAppContext) {
    let mut window = window_with_two_panes(Platform::Mac, cx);
    window.split_to_the_right();
    let narrow = window.focused_pane();
    window.receive(worktree_event(narrow, WORKTREE));

    assert_refused(ShortcutAction::SplitRightInWorktree, NO_ROOM, &mut window);
    window.press_shortcut(ShortcutAction::SplitDownInWorktree);
    assert_eq!(worktree_requests(&window).len(), 1);
}

#[gpui::test]
fn without_a_pane_only_commands_that_need_none_are_available(cx: &mut TestAppContext) {
    let window = window_in_a_worktree(Platform::Mac, cx);
    let reason_without_a_pane = |action| {
        window.application.read_with(window.cx, |application, _| {
            application.availability_of(action, None).reason()
        })
    };
    let reasons = MENU_COMMANDS.map(|command| reason_without_a_pane(command.action));

    assert_eq!(
        reasons,
        [
            Some(NEEDS_A_REPOSITORY),
            Some(NEEDS_A_REPOSITORY),
            Some(NEEDS_A_REPOSITORY),
            None,
            Some("Needs a pane in a worktree"),
            Some("Needs a tab with several panes"),
            None,
            Some("Needs an open tab"),
        ]
    );
}

fn types_something(request: &Request) -> bool {
    let Request::Pane { request, .. } = request else {
        return false;
    };
    match request {
        PaneRequest::PressKey(press) => press.action != KeyAction::Release,
        PaneRequest::TypeText(_) | PaneRequest::Paste(_) => true,
        _ => false,
    }
}

#[gpui::test]
fn no_shortcut_types_into_or_stops_a_busy_pane(cx: &mut TestAppContext) {
    for command in &MENU_COMMANDS {
        let mut window = window_with_two_panes(Platform::Mac, cx);
        let busy = window.focused_pane();
        window.receive(running_event(busy, "cargo build"));

        press_keys(command, &mut window);

        assert!(!window.has_sent(types_something), "{}", command.action);
        assert!(!window.has_sent(|request| *request == Request::ClosePane(busy)));
    }
}

fn shows_keys(command: &MenuCommand, window: &mut WindowTester<'_>, platform: Platform) -> bool {
    open_menu(command.menu, window);
    assert!(
        window
            .accessible("MenuItem", command.action.label())
            .is_some()
    );
    window.is_on_screen(&command.selector_with_keys(platform))
}

#[gpui::test]
fn the_menus_show_the_keys_that_are_set(cx: &mut TestAppContext) {
    for platform in [Platform::Mac, Platform::Windows] {
        let mut window = window_with_two_panes(platform, cx);
        for command in &MENU_COMMANDS {
            let shows_keys = shows_keys(command, &mut window, platform);
            assert!(shows_keys, "{}", command.action);
        }
    }
}

#[gpui::test]
fn a_menu_item_that_can_not_be_used_shows_its_reason_instead_of_its_keys(cx: &mut TestAppContext) {
    let mut window = window_on(Platform::Mac, cx);

    assert!(!shows_keys(&MENU_COMMANDS[0], &mut window, Platform::Mac));
    assert!(window.is_on_screen("New worktree: Needs a local git repository"));
}

#[gpui::test]
fn the_worktree_that_goes_is_named_instead_of_the_keys(cx: &mut TestAppContext) {
    let mut window = window_in_a_worktree(Platform::Mac, cx);
    let pane = window.focused_pane();
    window.receive(agent_event(pane, AgentStatus::Working));
    window.receive(agent_place_event(pane, place_in_worktree("agent-own")));

    open_menu(MenuPlace::Pane, &mut window);

    let item = "Close pane and remove worktree";
    assert!(window.is_on_screen(&format!("{item}: Shell worktree: {WORKTREE}")));
}

#[gpui::test]
fn the_pane_menu_offers_what_is_available(cx: &mut TestAppContext) {
    let items = [
        ("Split right", ShortcutAction::SplitRight),
        ("Split down", ShortcutAction::SplitDown),
        ("Zoom", ShortcutAction::Zoom),
        ("Make all panes equal", ShortcutAction::EqualPanes),
    ];
    for has_two_panes in [false, true] {
        let mut window = WindowTester::open(SampleSetup::default(), cx);
        if has_two_panes {
            window.split_to_the_right();
        }
        let pane = window.focused_pane();
        open_menu(MenuPlace::Pane, &mut window);
        let elements = window.accessible_elements();
        for (label, action) in items {
            let item = elements
                .iter()
                .find(|item| item.role() == "MenuItem" && item.label().starts_with(label));
            let availability = window.application.read_with(window.cx, |application, _| {
                application.availability_of(action, Some(pane))
            });
            assert_eq!(
                item.unwrap().can_be_used(),
                availability.is_available(),
                "{label}"
            );
        }
    }
}
