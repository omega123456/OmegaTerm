use gpui::{KeyDownEvent, KeyUpEvent, Keystroke, TestAppContext};
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::input::{Key, NamedKey};
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::requests::{PaneRequest, Request};
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::application::worktrees::support::{answer_with, overview};
use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{agent_event, running_event, waiting_event};
use crate::support::sample_project::{package_command, package_source};
use crate::support::window_tester::WindowTester;
use crate::support::worktrees::{main_checkout, repository_event};

use super::support::{
    PALETTE, ReadProject, chosen_filter, deliver, folder_of, open_named_tab, open_palette,
    open_project_filter, shells_of_panes, types_into_a_pane,
};

const REPEATS: usize = 5;

fn send_enter(keys: &'static str, is_held: bool, window: &mut WindowTester<'_>) {
    window.cx.simulate_event(KeyDownEvent {
        keystroke: Keystroke::parse(keys).unwrap(),
        is_held,
        prefer_character_input: false,
    });
    window.cx.run_until_parked();
}

fn repeat_enter(keys: &'static str, window: &mut WindowTester<'_>) {
    for _ in 0..REPEATS {
        send_enter(keys, true, window);
    }
}

fn let_go_of_enter(window: &mut WindowTester<'_>) {
    let keystroke = Keystroke::parse("enter").unwrap();
    window.cx.simulate_event(KeyUpEvent { keystroke });
    window.cx.run_until_parked();
}

fn sent_enters(window: &WindowTester<'_>) -> usize {
    let requests = window.requests.all().into_iter();
    requests
        .filter(|request| match request {
            Request::Pane {
                request: PaneRequest::PressKey(press),
                ..
            } => press.key == Key::Named(NamedKey::Enter),
            _ => false,
        })
        .count()
}

fn open_beside_a_waiting_agent(cx: &mut TestAppContext) -> WindowTester<'_> {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let agent = window.focused_pane();
    window.receive(agent_event(agent, AgentStatus::NeedsYou));
    open_named_tab("Work", &mut window);
    open_palette(&mut window);
    window
}

#[gpui::test]
fn a_held_enter_never_reaches_the_pane_that_gets_the_keyboard(cx: &mut TestAppContext) {
    let mut window = open_beside_a_waiting_agent(cx);

    send_enter("enter", false, &mut window);
    assert!(!window.is_on_screen(PALETTE));
    assert!(window.has_keyboard_on("Terminal"));
    repeat_enter("enter", &mut window);
    let_go_of_enter(&mut window);
    assert_eq!(sent_enters(&window), 0);
    assert!(!window.has_sent(types_into_a_pane));

    window.press("enter");
    assert!(window.has_sent(types_into_a_pane));
}

#[gpui::test]
fn a_new_press_is_heard_although_the_release_was_never_told(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    let folder = folder_of(pane, &window);
    let commands = vec![package_command(&folder, "dev", "vite")];
    window.receive(waiting_event(pane));
    open_project_filter(&mut window);
    deliver(
        ReadProject::with(vec![package_source(&folder, commands)]),
        &mut window,
    );

    window.cx.simulate_keystrokes("cmd-enter");
    window.cx.run_until_parked();
    assert_ne!(window.focused_pane(), pane);
    repeat_enter("cmd-enter", &mut window);
    repeat_enter("enter", &mut window);
    assert_eq!(sent_enters(&window), 0);

    send_enter("enter", false, &mut window);
    assert_eq!(sent_enters(&window), 1);
}

#[gpui::test]
fn the_enter_that_showed_the_agents_does_not_choose_one(cx: &mut TestAppContext) {
    let mut window = open_beside_a_waiting_agent(cx);
    let work = window.focused_pane();

    window.type_instead("agent overview");
    send_enter("enter", false, &mut window);
    repeat_enter("enter", &mut window);
    let_go_of_enter(&mut window);
    assert!(window.is_on_screen(PALETTE));
    assert_eq!(chosen_filter(&mut window), "Agents");
    assert_eq!(window.focused_pane(), work);

    window.press("enter");
    assert_ne!(window.focused_pane(), work);
}

#[gpui::test]
fn a_held_enter_does_not_answer_the_dialog_that_opens(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    window.receive(repository_event(pane, main_checkout()));
    open_palette(&mut window);
    window.type_instead("new worktree");
    send_enter("enter", false, &mut window);
    answer_with(&mut window, overview());
    let before = window.requests.all();

    repeat_enter("enter", &mut window);
    let_go_of_enter(&mut window);
    assert_eq!(window.requests.all(), before);

    window.press("enter");
    assert_ne!(window.requests.all(), before);
}

#[gpui::test]
fn the_enter_that_opened_the_project_filter_does_not_insert_a_command(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    let folder = folder_of(pane, &window);
    let commands = vec![package_command(&folder, "dev", "vite")];
    window.receive(waiting_event(pane));
    open_palette(&mut window);
    deliver(
        ReadProject::with(vec![package_source(&folder, commands)]),
        &mut window,
    );
    window.type_instead(ShortcutAction::ProjectCommands.label());

    send_enter("enter", false, &mut window);
    repeat_enter("enter", &mut window);
    assert!(window.is_on_screen(PALETTE));
    let_go_of_enter(&mut window);
    window.press("enter");
    assert!(!window.is_on_screen(PALETTE));
}

#[gpui::test]
fn a_held_enter_does_not_answer_a_question(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    open_named_tab("Work", &mut window);
    let busy = window.focused_pane();
    window.receive(running_event(busy, "cargo test"));
    open_palette(&mut window);
    window.type_instead("close pane");

    send_enter("enter", false, &mut window);
    repeat_enter("enter", &mut window);
    let_go_of_enter(&mut window);

    let is_asked = window.application.read_with(&*window.cx, |application, _| {
        application.question().is_some()
    });
    assert!(is_asked);
    assert!(window.workspace().pane(busy).is_some());
    window.go_to_with_tab_key("Close and stop");
    window.press("enter");
    assert!(window.workspace().pane(busy).is_none());
}

#[gpui::test]
fn a_held_enter_opens_one_tab_and_never_reaches_it(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    open_palette(&mut window);
    window.type_instead("new bash tab");

    send_enter("enter", false, &mut window);
    repeat_enter("enter", &mut window);
    let_go_of_enter(&mut window);

    assert_eq!(shells_of_panes(&window), [ShellId::Zsh, ShellId::Bash]);
    assert!(!window.has_sent(types_into_a_pane));
}

#[gpui::test]
fn a_held_enter_changes_nothing_in_the_settings_that_open(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    open_palette(&mut window);
    window.type_instead("settings: mouse");
    send_enter("enter", false, &mut window);
    let before = window.requests.all();

    repeat_enter("enter", &mut window);
    let_go_of_enter(&mut window);

    let page = window
        .application
        .read_with(&*window.cx, |application, _| application.settings_page());
    assert_eq!(page, Some(SettingsPage::Mouse));
    assert_eq!(window.requests.all(), before);
}
