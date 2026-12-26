use gpui::TestAppContext;
use omegaterm_app::alerts::alert_centre::{open_tagged_pane, tag_of_agents};
use omegaterm_app::alerts::sound::Tune;
use omegaterm_engine::contract::background_agents::{
    AgentPlace, BackgroundAgent, BackgroundStarter,
};
use omegaterm_engine::contract::notices::NoticeKind;
use omegaterm_engine::contract::settings::{AlertSettings, AlertSound, Settings};

use crate::support::clickable::{Clickable, assert_all_show_that_they_can_be_clicked};
use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{background_agent, notice_event};
use crate::support::window_tester::WindowTester;

use super::sample_offers::{
    TIME_FOR_ONE_GROUP, agents_of, from, has_text, message, receive_agents, receive_one_agent,
};

fn offered_places(window: &mut WindowTester<'_>) -> Vec<&'static str> {
    AgentPlace::ALL
        .iter()
        .map(|place| place.name())
        .filter(|name| window.is_on_screen(&format!("place-{name}")))
        .collect()
}

#[gpui::test]
fn one_pane_gets_one_row_and_a_new_tab(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);

    receive_one_agent(&mut window);

    assert_eq!(
        offered_places(&mut window),
        [
            "below_starter",
            "right_of_starter",
            "above_starter",
            "left_of_starter",
            "new_tab"
        ]
    );
    assert!(window.has_keyboard_on("Terminal"));
}

#[gpui::test]
fn several_panes_get_both_rows(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.split_to_the_right();

    receive_one_agent(&mut window);

    assert_eq!(offered_places(&mut window).len(), AgentPlace::ALL.len());
}

#[gpui::test]
fn an_agent_whose_starter_was_closed_can_only_go_to_a_new_tab(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);

    let agent = background_agent("Fix the login", BackgroundStarter::ClosedPane);
    receive_agents(&mut window, &[agent]);

    assert_eq!(offered_places(&mut window), ["new_tab"]);
}

#[gpui::test]
fn agents_that_were_already_running_get_no_card(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);

    let agent = BackgroundAgent {
        is_new: false,
        ..background_agent("Fix the login", from(window.focused_pane()))
    };
    receive_agents(&mut window, &[agent]);

    assert!(!window.is_on_screen("agent-card"));
}

#[gpui::test]
fn the_card_goes_away_when_its_agent_ends(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    receive_one_agent(&mut window);
    assert!(window.is_on_screen("agent-card"));

    receive_agents(&mut window, &[]);

    assert!(!window.is_on_screen("agent-card"));
}

#[gpui::test]
fn the_keyboard_returns_to_the_terminal_when_the_agent_ends(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    receive_one_agent(&mut window);
    window.press("cmd-i");

    receive_agents(&mut window, &[]);

    assert!(window.has_keyboard_on("Terminal"));
}

#[gpui::test]
fn typing_shrinks_the_card_and_choose_brings_it_back(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    receive_one_agent(&mut window);

    window.press("l");
    assert!(window.is_on_screen("agents-in-one-line"));
    assert!(!window.is_on_screen("agent-card"));
    assert!(has_text(&mut window, "Open \"Fix the login\"?"));

    window.press("cmd-i enter");
    assert!(window.is_on_screen("agent-card"));
    assert!(window.has_keyboard_on("Open below the agent that started it"));
}

#[gpui::test]
fn the_keyboard_alone_can_choose_a_place(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let starter = window.focused_pane();
    receive_one_agent(&mut window);

    window.press("cmd-i");
    assert!(window.has_keyboard_on("Open below the agent that started it"));
    window.press("right");
    assert!(window.has_keyboard_on("Open to the right of the agent that started it"));
    assert!(window.is_on_screen("area-for-agents"));
    window.press("enter");

    let panes = window.shown_tab().splits.pane_ids();
    assert_eq!(panes.len(), 2);
    assert_eq!(panes[0], starter);
    assert_eq!(window.focused_pane(), panes[1]);
    assert!(window.has_keyboard_on("Terminal"));
}

#[gpui::test]
fn escape_puts_the_agent_under_the_bell(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    receive_one_agent(&mut window);

    window.press("cmd-i escape");

    assert!(!window.is_on_screen("agent-card"));
    assert!(window.has_keyboard_on("Terminal"));
    assert_eq!(
        message(&window).unwrap(),
        "\"Fix the login\" keeps running under the bell"
    );
}

#[gpui::test]
fn show_again_opens_the_list_under_the_bell(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    receive_one_agent(&mut window);
    window.click("not-now");

    window.click("show-agents-again");

    assert!(window.is_on_screen("notice-list"));
}

#[gpui::test]
fn pointing_at_a_place_shows_it_in_the_window(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    receive_one_agent(&mut window);
    assert!(!window.is_on_screen("area-for-agents"));

    let below = window.place_of("place-below_starter").center();
    window.move_pointer_to(below);
    let area = window.place_of("area-for-agents");
    let panes = window.place_of("panes");
    assert!(area.top() > panes.center().y - gpui::px(2.0));

    let new_tab = window.place_of("place-new_tab").center();
    window.move_pointer_to(new_tab);
    assert!(!window.is_on_screen("area-for-agents"));
}

#[gpui::test]
fn agents_started_shortly_after_each_other_are_announced_once(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    window.go_to_the_background();

    receive_agents(&mut window, &agents_of(pane, 1));
    window.let_time_pass(TIME_FOR_ONE_GROUP / 2);
    receive_agents(&mut window, &agents_of(pane, 3));
    assert_eq!(window.system.notifications(), []);
    window.let_time_pass(TIME_FOR_ONE_GROUP);

    let notifications = window.system.notifications();
    assert_eq!(notifications.len(), 1);
    assert_eq!(notifications[0].title, "3 background agents started");
    assert_eq!(notifications[0].body, "Click to choose where they open.");
    assert_eq!(notifications[0].tag, tag_of_agents());
}

#[gpui::test]
fn choosing_the_notification_gives_the_card_the_keyboard(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    receive_one_agent(&mut window);

    window.change(|application, cx| open_tagged_pane(application, &tag_of_agents(), cx));

    assert!(window.has_keyboard_on("Open below the agent that started it"));
}

#[gpui::test]
fn the_notification_goes_away_with_the_question(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    receive_one_agent(&mut window);

    window.click("place-new_tab");

    assert_eq!(window.system.dismissed(), [tag_of_agents()]);
}

fn tunes_for_an_agent(sound: AlertSound, cx: &mut TestAppContext) -> Vec<Tune> {
    let settings = Settings {
        alerts: AlertSettings {
            sound,
            ..AlertSettings::default()
        },
        ..Settings::default()
    };
    let setup = SampleSetup {
        settings,
        ..SampleSetup::default()
    };
    let mut window = WindowTester::open(setup, cx);
    receive_one_agent(&mut window);
    window.let_time_pass(TIME_FOR_ONE_GROUP);
    window.system.tunes()
}

#[gpui::test]
fn a_sound_is_only_played_when_every_alert_has_one(cx: &mut TestAppContext) {
    assert_eq!(tunes_for_an_agent(AlertSound::NeedsYou, cx), []);
    assert_eq!(tunes_for_an_agent(AlertSound::All, cx), [Tune::Done]);
}

#[gpui::test]
fn popups_stand_above_the_card(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.cx.update(|_, cx| cx.set_reduce_motion(true));
    let pane = window.focused_pane();
    window.change(|application, cx| application.open_default_tab(cx));
    receive_one_agent(&mut window);

    window.receive(notice_event(pane, NoticeKind::Done));

    let popup = window.place_of(&format!("popup-{pane}"));
    let card = window.place_of("agent-card");
    assert!(popup.bottom() <= card.top());
}

#[gpui::test]
fn every_part_of_the_card_shows_that_it_can_be_clicked(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.cx.update(|_, cx| cx.set_reduce_motion(true));
    let before = Clickable::all_in_window(window.cx);
    receive_one_agent(&mut window);

    let added: Vec<Clickable> = Clickable::all_in_window(window.cx)
        .into_iter()
        .filter(|clickable| !before.contains(clickable))
        .collect();

    assert_all_show_that_they_can_be_clicked(&added, window.cx);
}
