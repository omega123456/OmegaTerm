use std::mem::discriminant;

use gpui::TestAppContext;
use omegaterm_app::application::events::{ApplicationEvent, PaneCommand};
use omegaterm_app::application::open_list::OpenList;
use omegaterm_app::application::state::Application;
use omegaterm_app::command_palette::action_rows::{ActionPlace, place_of_action};
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::shells::{Platform, ShellId};
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::settings::shortcut_details::ShortcutGroup;

use crate::application::worktrees::support::note_of;
use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::agent_event;
use crate::support::window_tester::WindowTester;
use crate::support::worktrees::worktree_event;

use super::support::{
    PALETTE, SETTINGS_PAGES, click_row, has_text, open_named_tab, open_palette, rename_shown_tab,
    run, search_and_choose, shells_of_panes,
};

const ACTIONS_IN_A_PART: usize = 5;
const COUNT_OF_PARTS: usize = 8;

#[derive(Debug, PartialEq)]
struct Outcome {
    panes_of_tabs: Vec<usize>,
    names_of_tabs: Vec<String>,
    position_of_focus: Option<usize>,
    group_count: usize,
    has_zoomed_pane: bool,
    open_list: Option<OpenList>,
    requests: Vec<String>,
    pane_commands: Vec<PaneCommand>,
    event_count: usize,
}

fn name_in_the_palette(action: ShortcutAction) -> &'static str {
    match action {
        ShortcutAction::MovePaneToOwnTab => "Move pane to its own tab",
        ShortcutAction::MoveTabToNewGroup => "Move tab to a new group",
        _ => action.label(),
    }
}

fn is_the_same_in_both_ways(request: &Request) -> bool {
    !matches!(
        request,
        Request::Pane { .. }
            | Request::SaveLayout(_)
            | Request::ProjectCommands(_)
            | Request::ReportVisiblePanes(_)
    )
}

fn is_a_wish_for_the_window(event: &ApplicationEvent) -> bool {
    matches!(
        event,
        ApplicationEvent::RenamingWanted(_)
            | ApplicationEvent::QuestionAsked
            | ApplicationEvent::SettingsShown
            | ApplicationEvent::LayoutNameWanted
            | ApplicationEvent::WorktreeListWanted
    )
}

fn outcome_in(window: &WindowTester<'_>) -> Outcome {
    let workspace = window.workspace();
    let focused = window.focused_pane();
    let requests = window.requests.all();
    let events = window.events();
    Outcome {
        panes_of_tabs: workspace
            .tabs_in_shown_order()
            .iter()
            .map(|tab| tab.splits.pane_ids().len())
            .collect(),
        names_of_tabs: window.tab_names(),
        position_of_focus: workspace
            .all_panes()
            .iter()
            .position(|pane| *pane == focused),
        group_count: workspace.layout().groups.len(),
        has_zoomed_pane: window.shown_tab().zoomed_pane.is_some(),
        open_list: window
            .application
            .read_with(&*window.cx, |application, _| application.open_list()),
        requests: requests
            .iter()
            .filter(|request| is_the_same_in_both_ways(request))
            .map(|request| format!("{:?}", discriminant(request)))
            .collect(),
        pane_commands: events
            .iter()
            .filter_map(|event| match event {
                ApplicationEvent::PaneCommandWanted(wanted) => Some(wanted.command),
                _ => None,
            })
            .collect(),
        event_count: events
            .iter()
            .filter(|event| is_a_wish_for_the_window(event))
            .count(),
    }
}

fn busy_window(platform: Platform, cx: &mut TestAppContext) -> WindowTester<'_> {
    let setup = SampleSetup {
        platform,
        ..SampleSetup::default()
    };
    let mut window = WindowTester::open(setup, cx);
    rename_shown_tab("Agent", &mut window);
    let agent = window.focused_pane();
    window.receive(agent_event(agent, AgentStatus::NeedsYou));
    open_named_tab("Closed", &mut window);
    run(ShortcutAction::CloseTab, &mut window);
    open_named_tab("Work", &mut window);
    window.split_to_the_right();
    let pane = window.focused_pane();
    window.receive(worktree_event(pane, "quiet-otter"));
    window
}

fn choose(action: ShortcutAction, window: &mut WindowTester<'_>) {
    open_palette(window);
    search_and_choose(name_in_the_palette(action), window);
}

fn is_available(action: ShortcutAction, window: &WindowTester<'_>) -> bool {
    let pane = window.focused_pane();
    window.application.read_with(&*window.cx, |application, _| {
        application
            .availability_of(action, Some(pane))
            .is_available()
    })
}

fn leave_a_palette_that_stayed_open(window: &mut WindowTester<'_>) {
    if window.is_on_screen(PALETTE) {
        window.press("escape escape");
    }
}

fn offered_actions() -> impl Iterator<Item = ShortcutAction> {
    let live = ShortcutGroup::ALL
        .into_iter()
        .flat_map(ShortcutGroup::actions);
    live.filter(|action| {
        let is_offered = place_of_action(*action) != ActionPlace::LeftOut;
        let is_checked_elsewhere = matches!(
            action,
            ShortcutAction::ProjectCommands
                | ShortcutAction::AgentOverview
                | ShortcutAction::SplitRightHere
                | ShortcutAction::SplitDownHere
        );
        is_offered && !is_checked_elsewhere
    })
}

fn assert_the_palette_does_the_same(part: usize, cx: &mut TestAppContext) {
    let actions = offered_actions()
        .skip(part * ACTIONS_IN_A_PART)
        .take(ACTIONS_IN_A_PART);
    for action in actions {
        let mut with_shortcut = busy_window(Platform::Mac, cx);
        run(action, &mut with_shortcut);
        let expected = outcome_in(&with_shortcut);

        let mut with_palette = busy_window(Platform::Mac, cx);
        let can_run = is_available(action, &with_palette);
        choose(action, &mut with_palette);

        assert_eq!(!with_palette.is_on_screen(PALETTE), can_run, "{action}");
        leave_a_palette_that_stayed_open(&mut with_palette);
        assert_eq!(outcome_in(&with_palette), expected, "{action}");
    }
}

#[test]
fn every_offered_action_is_in_a_part() {
    assert_eq!(
        offered_actions().count().div_ceil(ACTIONS_IN_A_PART),
        COUNT_OF_PARTS
    );
}

#[gpui::test]
fn the_first_actions_run_once_as_from_a_shortcut(cx: &mut TestAppContext) {
    assert_the_palette_does_the_same(0, cx);
}

#[gpui::test]
fn the_second_actions_run_once_as_from_a_shortcut(cx: &mut TestAppContext) {
    assert_the_palette_does_the_same(1, cx);
}

#[gpui::test]
fn the_third_actions_run_once_as_from_a_shortcut(cx: &mut TestAppContext) {
    assert_the_palette_does_the_same(2, cx);
}

#[gpui::test]
fn the_fourth_actions_run_once_as_from_a_shortcut(cx: &mut TestAppContext) {
    assert_the_palette_does_the_same(3, cx);
}

#[gpui::test]
fn the_fifth_actions_run_once_as_from_a_shortcut(cx: &mut TestAppContext) {
    assert_the_palette_does_the_same(4, cx);
}

#[gpui::test]
fn the_sixth_actions_run_once_as_from_a_shortcut(cx: &mut TestAppContext) {
    assert_the_palette_does_the_same(5, cx);
}

#[gpui::test]
fn the_seventh_actions_run_once_as_from_a_shortcut(cx: &mut TestAppContext) {
    assert_the_palette_does_the_same(6, cx);
}

#[gpui::test]
fn the_last_actions_run_once_as_from_a_shortcut(cx: &mut TestAppContext) {
    assert_the_palette_does_the_same(7, cx);
}

#[gpui::test]
fn an_action_runs_on_the_pane_from_which_the_palette_was_opened(cx: &mut TestAppContext) {
    for platform in [Platform::Mac, Platform::Windows] {
        let mut window = busy_window(platform, cx);
        let source = window.focused_pane();
        open_palette(&mut window);
        window.type_instead("Move pane to its own tab");
        window.change(Application::open_default_tab);

        window.press("enter");

        let own_tab = window.shown_tab();
        assert_eq!(own_tab.focused_pane, source);
        assert_eq!(own_tab.splits.pane_ids(), [source]);
    }
}

#[gpui::test]
fn a_click_runs_an_action(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    open_palette(&mut window);

    click_row("Split right", &mut window);

    assert!(!window.is_on_screen(PALETTE));
    assert_eq!(window.shown_tab().splits.pane_ids().len(), 2);
}

#[gpui::test]
fn shortcuts_that_have_nothing_to_do_stay_as_quiet_as_before(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let before = window.workspace();

    for action in [
        ShortcutAction::Zoom,
        ShortcutAction::EqualPanes,
        ShortcutAction::FocusLeft,
        ShortcutAction::ResizeLeft,
        ShortcutAction::NextTab,
        ShortcutAction::ReopenClosed,
    ] {
        window.press_shortcut(action);
        assert_eq!(note_of(&window), None, "{action}");
        assert_eq!(window.workspace(), before, "{action}");
    }
}

fn assert_a_new_tab_opens_as_from_the_menu(name: &str, shell: &ShellId, cx: &mut TestAppContext) {
    let platform = shell.platform();
    let mut with_menu = busy_window(platform, cx);
    with_menu.change(|application, cx| application.open_tab(shell, cx));
    let expected = outcome_in(&with_menu);

    let mut with_palette = busy_window(platform, cx);
    open_palette(&mut with_palette);
    search_and_choose(name, &mut with_palette);

    assert_eq!(outcome_in(&with_palette), expected, "{name}");
    let workspace = with_palette.workspace();
    assert_eq!(workspace.focused_pane().unwrap().shell, *shell);
    assert!(with_palette.has_keyboard_on("Terminal"));
}

#[gpui::test]
fn each_shell_of_a_mac_opens_one_tab_as_from_the_menu(cx: &mut TestAppContext) {
    assert_a_new_tab_opens_as_from_the_menu("New zsh tab", &ShellId::Zsh, cx);
    assert_a_new_tab_opens_as_from_the_menu("New bash tab", &ShellId::Bash, cx);
    assert_a_new_tab_opens_as_from_the_menu("New fish tab", &ShellId::Fish, cx);
}

#[gpui::test]
fn each_shell_of_windows_opens_one_tab_as_from_the_menu(cx: &mut TestAppContext) {
    let ubuntu = ShellId::Wsl("Ubuntu".into());
    assert_a_new_tab_opens_as_from_the_menu("New PowerShell tab", &ShellId::PowerShell, cx);
    assert_a_new_tab_opens_as_from_the_menu("New cmd tab", &ShellId::Cmd, cx);
    assert_a_new_tab_opens_as_from_the_menu("New Git Bash tab", &ShellId::GitBash, cx);
    assert_a_new_tab_opens_as_from_the_menu("New Ubuntu (WSL) tab", &ubuntu, cx);
}

#[gpui::test]
fn each_settings_page_opens_also_when_another_one_is_open(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);

    for (name, page) in SETTINGS_PAGES.into_iter().zip(SettingsPage::ALL) {
        open_palette(&mut window);
        search_and_choose(name, &mut window);

        let shown = window
            .application
            .read_with(&*window.cx, |application, _| application.settings_page());
        assert_eq!(shown, Some(*page), "{name}");
        assert!(!window.is_on_screen(PALETTE), "{name}");
    }
    assert_eq!(window.tab_names().len(), 1);
}

#[gpui::test]
fn a_click_opens_a_new_tab_and_a_settings_page(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    open_palette(&mut window);
    window.type_instead("new");
    click_row("New bash tab", &mut window);
    assert_eq!(shells_of_panes(&window), [ShellId::Zsh, ShellId::Bash]);

    open_palette(&mut window);
    window.type_instead("settings");
    click_row("Settings: Alerts", &mut window);
    let shown = window
        .application
        .read_with(&*window.cx, |application, _| application.settings_page());
    assert_eq!(shown, Some(SettingsPage::Alerts));
}

#[gpui::test]
fn enter_runs_a_new_tab_and_a_settings_page_but_the_keys_for_a_new_pane_do_not(
    cx: &mut TestAppContext,
) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let before = window.workspace();
    open_palette(&mut window);

    for name in ["New bash tab", "Settings: Look"] {
        window.type_instead(name);
        assert!(has_text("Run", &mut window), "{name}");
        window.press("cmd-enter");
        window.press("cmd-d");
        assert!(window.is_on_screen(PALETTE), "{name}");
        assert_eq!(window.workspace(), before, "{name}");
    }
}
