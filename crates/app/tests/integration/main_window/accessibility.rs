use gpui::TestAppContext;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::agents::AgentStatus;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::agent_event;
use crate::support::window_tester::{AccessibleElement, WindowTester};

fn window_with_everything(cx: &mut TestAppContext) -> WindowTester<'_> {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let first_tab = window.shown_tab().id;
    window.change(Application::add_group);
    let group = window.workspace().layout().groups[0].id;
    window.change(|application, cx| {
        application.change_with(
            |workspace| {
                workspace
                    .with_renamed_tab(first_tab, "Notes")
                    .with_renamed_group(group, "Servers")
                    .with_tab_in_group(first_tab, Some(group))
            },
            cx,
        );
    });
    let waiting_pane = window.focused_pane();
    window.receive(agent_event(waiting_pane, AgentStatus::NeedsYou));
    window.change(Application::open_default_tab);
    window.split_to_the_right();
    window
}

const EXPECTED: [(&str, &str); 17] = [
    ("Button", "Shrink or open the tab bar (Cmd+B)"),
    ("Button", "Split right (Cmd+D)"),
    ("Button", "Split down (Cmd+Shift+D)"),
    ("Button", "Settings (Cmd+,)"),
    ("Button", "Layouts"),
    ("Button", "Snapshots"),
    ("Button", "Notifications (Cmd+I)"),
    ("Button", "Agents (Cmd+Shift+J)"),
    ("Button", "New terminal (Cmd+T)"),
    ("Button", "Choose a shell, worktree or group"),
    ("Button", "1 agent needs you"),
    ("Button", "Servers, 2 tabs"),
    ("Button", "More for Servers"),
    ("Tab", "Notes, zsh, Needs you"),
    ("Tab", "~, zsh, Idle"),
    ("Splitter", "Resize panes"),
    ("Region", "zsh"),
];

#[gpui::test]
fn every_part_of_the_window_has_a_name_and_a_role(cx: &mut TestAppContext) {
    let mut window = window_with_everything(cx);
    let elements = window.accessible_elements();

    for (role, label) in EXPECTED {
        let is_there = elements
            .iter()
            .any(|element| element.role() == role && element.label() == label);
        assert!(is_there, "there is no {role} called {label}");
    }
}

#[gpui::test]
fn nothing_the_keyboard_reaches_is_without_a_name(cx: &mut TestAppContext) {
    let mut window = window_with_everything(cx);

    let nameless: Vec<AccessibleElement> = window
        .accessible_elements()
        .into_iter()
        .filter(|element| element.can_be_used() && element.label().is_empty())
        .collect();

    assert!(nameless.is_empty(), "{nameless:?}");
}

#[gpui::test]
fn tabs_groups_and_dialogs_report_their_state(cx: &mut TestAppContext) {
    let mut window = window_with_everything(cx);

    let shown = window.accessible("Tab", "~, zsh, Idle").unwrap();
    let hidden = window.accessible("Tab", "Notes, zsh, Needs you").unwrap();
    let group = window.accessible("Button", "Servers, 2 tabs").unwrap();
    assert_eq!(*shown.state("selected"), true);
    assert_eq!(*hidden.state("selected"), false);
    assert_eq!(*group.state("expanded"), true);

    window.change(Application::quit_when_agreed);
    let question = "Quit omegaTerm and stop 1 agent?";
    assert!(window.accessible("AlertDialog", question).is_some());
    assert!(window.accessible("Button", "Quit and stop").is_some());
}
