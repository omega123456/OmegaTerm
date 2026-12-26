use gpui::TestAppContext;
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::background_agents::BackgroundAgent;

use crate::support::clickable::{Clickable, assert_all_show_that_they_can_be_clicked};
use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

use super::sample_offers::{
    agents_from_many_projects, agents_of, message, receive_agents, receive_one_agent,
};

fn shown_projects(window: &mut WindowTester<'_>) -> usize {
    let elements = window.accessible_elements();
    let rows = elements
        .iter()
        .filter(|element| element.id().contains("agents-of-") && element.role() == "Button");
    rows.count()
}

fn bell_label(window: &mut WindowTester<'_>) -> String {
    let elements = window.accessible_elements();
    let bell = elements
        .iter()
        .find(|element| element.label().starts_with("Notifications"));
    bell.unwrap().label().to_owned()
}

#[gpui::test]
fn the_bell_counts_the_agents_until_they_are_opened(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    receive_one_agent(&mut window);
    let with_one = "Notifications, 1 agent waiting to open (Cmd+I)";
    assert_eq!(bell_label(&mut window), with_one);

    window.click("not-now");
    assert_eq!(bell_label(&mut window), with_one);
    assert!(window.is_on_screen("agents-under-the-bell"));

    window.click("notifications");
    window.click(&format!("agents-of-{}", window.focused_pane()));
    window.click("place-below_starter");

    assert_eq!(bell_label(&mut window), "Notifications (Cmd+I)");
    assert!(!window.is_on_screen("notice-list"));
    assert!(window.has_keyboard_on("Terminal"));
}

#[gpui::test]
fn opening_the_list_takes_the_card_away_for_good(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    receive_one_agent(&mut window);

    window.click("notifications");
    assert!(window.is_on_screen("agents-waiting-to-open"));
    assert!(!window.is_on_screen("agent-card"));

    window.click("close-notifications");
    assert!(!window.is_on_screen("agent-card"));
    assert_eq!(
        message(&window).unwrap(),
        "1 agent still waiting under the bell"
    );
}

#[gpui::test]
fn the_list_has_no_part_for_agents_when_none_wait(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);

    window.click("notifications");
    assert!(!window.is_on_screen("agents-waiting-to-open"));

    window.press("escape");
    assert_eq!(message(&window), None);
}

#[gpui::test]
fn projects_that_need_the_person_come_first(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let first = window.focused_pane();
    window.change(|application, cx| application.open_default_tab(cx));
    let second = window.focused_pane();
    let working = agents_of(first, 1);
    let needs_you = agents_of(second, 1)
        .into_iter()
        .map(|agent| BackgroundAgent {
            status: AgentStatus::NeedsYou,
            ..agent
        });
    let agents: Vec<BackgroundAgent> = working.into_iter().chain(needs_you).collect();
    receive_agents(&mut window, &agents);

    window.click("notifications");

    let working = window.place_of(&format!("agents-of-{first}"));
    let waiting = window.place_of(&format!("agents-of-{second}"));
    assert!(waiting.top() < working.top());
}

#[gpui::test]
fn many_projects_can_be_filtered_by_agent(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    agents_from_many_projects(&mut window, 8);
    let wanted = window.focused_pane();
    window.click("notifications");
    assert_eq!(shown_projects(&mut window), 8);

    window.go_to_with_tab_key("Filter by project or agent");
    window.type_instead(&format!("AGENT 1 OF {wanted}"));

    assert_eq!(shown_projects(&mut window), 1);
    assert!(window.is_on_screen(&format!("agents-of-{wanted}")));

    window.type_instead("nothing like this");
    assert_eq!(shown_projects(&mut window), 0);
}

#[gpui::test]
fn selected_projects_open_in_a_tab_each(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    agents_from_many_projects(&mut window, 3);
    window.click("notifications");

    window.click("select-all-agents");
    window.click("open-agents-in-tabs");

    assert_eq!(window.workspace().layout().tabs.len(), 6);
    assert!(!window.is_on_screen("notice-list"));
    assert_eq!(
        message(&window).unwrap(),
        "Opened 3 agents, one tab per project"
    );

    window.click("after-opening-agents");
    assert_eq!(window.workspace().layout().tabs.len(), 3);
}

#[gpui::test]
fn the_list_stays_while_other_projects_wait(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    agents_from_many_projects(&mut window, 2);
    let pane = window.focused_pane();
    window.click("notifications");

    window.click(&format!("select-agents-of-{pane}"));
    window.click("open-agents-in-tabs");

    assert!(window.is_on_screen("notice-list"));
    assert_eq!(shown_projects(&mut window), 1);
}

#[gpui::test]
fn more_than_ten_agents_open_only_after_a_question(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    agents_from_many_projects(&mut window, 11);
    window.click("notifications");
    window.click("select-all-agents");

    window.click("open-agents-in-tabs");
    assert_eq!(window.workspace().layout().tabs.len(), 11);
    let title = window.application.read_with(window.cx, |application, _| {
        application
            .question()
            .map(|question| question.title.clone())
    });
    assert_eq!(title.unwrap(), "Open 11 agents?");

    window.click("Open");
    assert_eq!(window.workspace().layout().tabs.len(), 22);
}

#[gpui::test]
fn the_pictures_of_a_project_fit_into_the_list(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.split_to_the_right();
    receive_one_agent(&mut window);
    window.click("notifications");

    window.click(&format!("agents-of-{}", window.focused_pane()));

    let list = window.place_of("notice-list");
    let new_tab = window.place_of("place-new_tab");
    assert!(new_tab.right() < list.right());
    let beside_the_starter = window.place_of("place-left_of_starter");
    assert!(beside_the_starter.right() <= new_tab.left());
}

#[gpui::test]
fn everything_in_the_list_shows_that_it_can_be_clicked(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.cx.update(|_, cx| cx.set_reduce_motion(true));
    receive_one_agent(&mut window);
    window.click("notifications");
    window.click("select-all-agents");
    window.click(&format!("agents-of-{}", window.focused_pane()));

    let in_the_part: Vec<Clickable> = Clickable::all_in_window(window.cx)
        .into_iter()
        .filter(|clickable| is_about_agents(clickable.selector()))
        .collect();

    assert_eq!(in_the_part.len(), 9, "{in_the_part:#?}");
    assert_all_show_that_they_can_be_clicked(&in_the_part, window.cx);
}

fn is_about_agents(selector: &str) -> bool {
    selector.contains("agents") || selector.starts_with("place-")
}
