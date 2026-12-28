use gpui::TestAppContext;
use omegaterm_app::command_palette::action_rows::{ActionPlace, place_of_action};
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::{KeyCombination, ShortcutAction};

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{agent_event, branch_event, running_event, waiting_event};
use crate::support::sample_project::{package_command, package_source};
use crate::support::window_tester::WindowTester;
use crate::support::worktrees::{main_checkout, repository_event, worktree_event};

use super::support::{
    PALETTE, ReadProject, deliver, folder_of, has_text, names, open_named_tab, open_palette,
    position_of, rename_shown_tab, rows, search_and_choose, selected_row,
};

const COUNT_OF_LISTED_ACTIONS: usize = 29;
const COUNT_OF_SEARCHED_ACTIONS: usize = 12;
const COUNT_OF_LEFT_OUT_ACTIONS: usize = 5;

struct VisitedTabs {
    notes: PaneId,
    api: PaneId,
}

fn visited_tabs(window: &mut WindowTester<'_>) -> VisitedTabs {
    rename_shown_tab("Notes", window);
    let notes = window.focused_pane();
    let api = open_named_tab("Api", window);
    open_named_tab("Work", window);
    VisitedTabs { notes, api }
}

fn go_through(panes: &[PaneId], window: &mut WindowTester<'_>) {
    for pane in panes {
        window.change(|application, cx| application.focus_pane(*pane, cx));
    }
}

#[test]
fn every_live_action_has_its_place() {
    let live = ShortcutAction::ALL
        .iter()
        .filter(|action| !action.is_retired());
    let places: Vec<ActionPlace> = live.map(|action| place_of_action(*action)).collect();
    let count = |wanted| places.iter().filter(|place| **place == wanted).count();

    assert_eq!(count(ActionPlace::Listed), COUNT_OF_LISTED_ACTIONS);
    assert_eq!(count(ActionPlace::OnlyInASearch), COUNT_OF_SEARCHED_ACTIONS);
    assert_eq!(count(ActionPlace::LeftOut), COUNT_OF_LEFT_OUT_ACTIONS);
}

#[gpui::test]
fn an_empty_search_shows_waiting_agents_recent_choices_panes_commands_and_actions(
    cx: &mut TestAppContext,
) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let tabs = visited_tabs(&mut window);
    let work = window.focused_pane();
    let waiting = open_named_tab("Agent", &mut window);
    window.receive(agent_event(waiting, AgentStatus::NeedsYou));
    window.receive(waiting_event(work));
    go_through(&[tabs.notes, work], &mut window);
    open_palette(&mut window);
    search_and_choose("Shrink the tab bar to icons", &mut window);
    let folder = folder_of(work, &window);
    let commands = ["one", "two", "three", "four", "five", "six"]
        .map(|name| package_command(&folder, name, "node task.mjs"));

    open_palette(&mut window);
    let sources = vec![package_source(&folder, commands.into())];
    deliver(ReadProject::with(sources), &mut window);

    assert_eq!(
        names(&mut window)[..10],
        [
            "Editing the tab bar",
            "Shrink the tab bar to icons",
            "Notes",
            "Api",
            "one",
            "two",
            "three",
            "four",
            "five",
            "Split right",
        ]
    );
    assert!(has_text("Project, 6", &mut window));
    assert!(has_text("Panes, 3", &mut window));
}

#[gpui::test]
fn the_current_pane_and_actions_that_make_no_sense_are_hidden(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    rename_shown_tab("Only tab", &mut window);
    let remove = "Close pane and remove worktree";
    let pane = window.focused_pane();
    window.receive(repository_event(pane, main_checkout()));
    open_palette(&mut window);

    let shown = names(&mut window);
    assert!(!shown.contains(&"Only tab".into()));
    assert!(!shown.contains(&remove.into()));

    window.receive(worktree_event(pane, "quiet-otter"));
    assert!(names(&mut window).contains(&remove.into()));
}

#[gpui::test]
fn rows_tell_the_pane_its_status_and_the_keys_that_act(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    rename_shown_tab("Dev server", &mut window);
    let server = window.focused_pane();
    window.receive(branch_event(server, "main"));
    window.receive(running_event(server, "pnpm run dev"));
    open_named_tab("Work", &mut window);
    open_palette(&mut window);

    let shown = rows(&mut window);
    assert_eq!(shown[0], "Dev server, Running, pnpm run dev, ~ · main");
    assert!(shown.contains(&"Split right, Cmd+D".into()));
    assert!(shown.contains(&"New worktree, Needs a local git repository".into()));
    assert!(
        shown.contains(
            &"Zoom pane, and back, Needs a tab with several panes, Cmd+Shift+Enter".into()
        )
    );
    assert!(
        shown
            .iter()
            .any(|row| row.starts_with("Move pane to its own tab"))
    );
    assert!(shown.contains(&"Move tab to a new group".into()));
}

#[gpui::test]
fn panes_of_one_tab_are_told_apart_by_their_titles(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    rename_shown_tab("Work", &mut window);
    let first = window.focused_pane();
    window.receive(running_event(first, "cargo watch"));
    window.split_to_the_right();
    open_palette(&mut window);

    assert_eq!(names(&mut window)[0], "Work · cargo watch");
}

#[gpui::test]
fn the_order_stays_while_statuses_change_and_the_selection_follows_its_row(
    cx: &mut TestAppContext,
) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let tabs = visited_tabs(&mut window);
    window.receive(agent_event(tabs.notes, AgentStatus::Working));
    open_palette(&mut window);
    let before = names(&mut window);
    window.press("down");
    assert!(selected_row(&mut window).unwrap().contains("Working"));

    window.receive(agent_event(tabs.notes, AgentStatus::NeedsYou));
    assert_eq!(names(&mut window), before);
    assert!(selected_row(&mut window).unwrap().contains("Needs you"));

    let folder = folder_of(window.focused_pane(), &window);
    let commands = vec![package_command(&folder, "dev", "vite")];
    deliver(
        ReadProject::with(vec![package_source(&folder, commands)]),
        &mut window,
    );
    window.receive(agent_event(tabs.api, AgentStatus::NeedsYou));
    assert!(selected_row(&mut window).unwrap().contains("Needs you"));
    assert_eq!(position_of("Api", &mut window), 0);

    window.press("escape");
    open_palette(&mut window);
    assert_eq!(names(&mut window)[..2], ["Editing the tab bar"; 2]);
}

#[gpui::test]
fn visits_and_choices_never_reach_the_saved_layout(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let tabs = visited_tabs(&mut window);
    go_through(&[tabs.notes, tabs.api], &mut window);
    open_palette(&mut window);
    window.type_instead("secret words");
    window.press("escape");
    search_and_choose("New group", &mut window);

    let requests = window.requests.all();
    let saved: Vec<String> = requests
        .iter()
        .filter(|request| !matches!(request, Request::Pane { .. }))
        .map(|request| format!("{request:?}"))
        .collect();
    assert!(!saved.is_empty());
    assert!(!saved.iter().any(|request| request.contains("secret words")));
    assert!(!saved.iter().any(|request| request.contains("last_visited")));
    let layout = window.workspace().layout().clone();
    assert!(requests.contains(&Request::SaveLayout(layout)));
}

#[gpui::test]
fn a_row_shows_changed_keys_and_none_that_do_not_act(cx: &mut TestAppContext) {
    let platform = Platform::Mac;
    let mut settings = Settings::default();
    let already_used_by_split = KeyCombination::read("Cmd+D", platform);
    settings.shortcuts[platform].insert(ShortcutAction::NewGroup, already_used_by_split);
    let of_the_palette = KeyCombination::read("Cmd+Shift+L", platform);
    settings.shortcuts[platform].insert(ShortcutAction::CommandPalette, of_the_palette);
    let setup = SampleSetup {
        settings,
        ..SampleSetup::default()
    };
    let mut window = WindowTester::open(setup, cx);

    window.press("cmd-shift-l");
    let shown = rows(&mut window);
    assert!(shown.contains(&"Split right, Cmd+D".into()));
    assert!(shown.contains(&"New group".into()));

    window.press("cmd-shift-l");
    assert!(!window.is_on_screen(PALETTE));
}
