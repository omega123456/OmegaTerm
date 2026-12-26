use std::sync::Arc;

use gpui::TestAppContext;
use omegaterm_app::background_agents::offers::ReasonToAsk;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::settings::{GeneralSettings, NewAgents, SettingChange, Settings};
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

use super::sample_offers::{
    TIME_FOR_ONE_GROUP, agents_of, message, receive_agents, receive_one_agent,
};

const MORE_SPLITS_THAN_FIT: usize = 8;

fn reason_to_ask(window: &WindowTester<'_>) -> ReasonToAsk {
    window.application.read_with(window.cx, |application, _| {
        application.agent_offers().reason()
    })
}

fn settings_with(new_agents: NewAgents) -> Settings {
    Settings {
        general: GeneralSettings {
            new_agents,
            ..GeneralSettings::default()
        },
        ..Settings::default()
    }
}

fn window_with(new_agents: NewAgents, cx: &mut TestAppContext) -> WindowTester<'_> {
    let setup = SampleSetup {
        settings: settings_with(new_agents),
        ..SampleSetup::default()
    };
    WindowTester::open(setup, cx)
}

#[gpui::test]
fn always_makes_the_chosen_place_the_usual_one(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    receive_one_agent(&mut window);

    window.click("always-open-this-way");
    window.click("place-right_of_starter");

    let always = SettingChange::NewAgents(NewAgents::RightOfStarter);
    assert!(window.has_changed_setting(&always));

    window.click("after-opening-agents");
    assert!(window.has_changed_setting(&SettingChange::NewAgents(NewAgents::Ask)));
}

#[gpui::test]
fn agents_open_at_the_usual_place_without_taking_the_keyboard(cx: &mut TestAppContext) {
    let mut window = window_with(NewAgents::RightOfTab, cx);
    let starter = window.focused_pane();

    receive_agents(&mut window, &agents_of(starter, 2));
    assert!(!window.is_on_screen("agent-card"));
    window.let_time_pass(TIME_FOR_ONE_GROUP);

    assert_eq!(window.shown_tab().splits.pane_ids().len(), 3);
    assert_eq!(window.focused_pane(), starter);
    assert_eq!(
        message(&window).unwrap(),
        "Opened 2 agents at the right edge, as always"
    );
}

#[gpui::test]
fn more_than_four_agents_are_asked_about(cx: &mut TestAppContext) {
    let mut window = window_with(NewAgents::NewTab, cx);
    let starter = window.focused_pane();

    receive_agents(&mut window, &agents_of(starter, 5));
    window.let_time_pass(TIME_FOR_ONE_GROUP);

    assert_eq!(window.workspace().all_panes(), [starter]);
    assert!(window.is_on_screen("agent-card"));
    assert_eq!(reason_to_ask(&window), ReasonToAsk::TooManyAtOnce);
}

#[gpui::test]
fn without_room_at_the_usual_place_the_card_asks(cx: &mut TestAppContext) {
    let mut window = window_with(NewAgents::BottomOfTab, cx);
    for _ in 0..MORE_SPLITS_THAN_FIT {
        window.press_shortcut(ShortcutAction::SplitDown);
    }
    let panes = window.workspace().all_panes();

    receive_one_agent(&mut window);
    window.let_time_pass(TIME_FOR_ONE_GROUP);

    assert_eq!(window.workspace().all_panes(), panes);
    assert!(window.is_on_screen("agent-card"));
    assert_eq!(reason_to_ask(&window), ReasonToAsk::NoRoomAtTheUsualPlace);
}

#[gpui::test]
fn agents_left_in_the_background_are_only_counted(cx: &mut TestAppContext) {
    let mut window = window_with(NewAgents::StayInBackground, cx);
    let starter = window.focused_pane();

    receive_agents(&mut window, &agents_of(starter, 2));
    window.let_time_pass(TIME_FOR_ONE_GROUP);

    assert_eq!(window.workspace().all_panes(), [starter]);
    assert!(!window.is_on_screen("agent-card"));
    assert_eq!(message(&window), None);
}

#[gpui::test]
fn a_change_of_the_setting_counts_for_the_next_agents(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.receive(Event::SettingsChanged(Arc::new(settings_with(
        NewAgents::NewTab,
    ))));

    receive_one_agent(&mut window);
    window.let_time_pass(TIME_FOR_ONE_GROUP);

    assert_eq!(window.workspace().layout().tabs.len(), 2);
}
