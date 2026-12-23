use gpui::TestAppContext;
use omegaterm_app::application::starting::follow_keyboard_layout;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::problems::Problem;
use omegaterm_engine::contract::remembered_state::RememberRequest;
use omegaterm_engine::contract::requests::Request;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::running_event;
use crate::support::window_tester::WindowTester;

#[gpui::test]
fn the_first_start_copies_the_history_in_and_remembers_it(cx: &mut TestAppContext) {
    let setup = SampleSetup {
        is_first_start: true,
        ..SampleSetup::default()
    };
    let mut window = WindowTester::open(setup, cx);
    assert!(window.has_sent(|request| *request == Request::ImportHistory));

    window.receive(Event::HistoryImported { entries: 3 });

    let remembered = Request::Remember(RememberRequest::HistoryImported);
    assert!(window.has_sent(|request| *request == remembered));
}

fn has_noted_the_tips(window: &WindowTester<'_>) -> bool {
    let noted = Request::Remember(RememberRequest::TipsShown);
    window.has_sent(|request| *request == noted)
}

fn dismiss_buttons(window: &mut WindowTester<'_>) -> usize {
    window
        .accessible_elements()
        .iter()
        .filter(|element| element.label().starts_with("Dismiss this tip"))
        .count()
}

#[gpui::test]
fn the_first_start_shows_the_tips_until_a_command_runs(cx: &mut TestAppContext) {
    let setup = SampleSetup {
        is_first_start: true,
        ..SampleSetup::default()
    };
    let mut window = WindowTester::open(setup, cx);
    assert_eq!(dismiss_buttons(&mut window), 0);

    window.receive(Event::HistoryImported { entries: 3 });
    assert_eq!(dismiss_buttons(&mut window), 3);
    assert!(has_noted_the_tips(&window));

    let pane = window.focused_pane();
    window.receive(running_event(pane, "ls"));
    assert_eq!(dismiss_buttons(&mut window), 0);
}

#[gpui::test]
fn the_tips_do_not_mention_a_history_that_was_not_copied(cx: &mut TestAppContext) {
    let setup = SampleSetup {
        is_first_start: true,
        ..SampleSetup::default()
    };
    let mut window = WindowTester::open(setup, cx);

    window.receive(Event::ProblemFound(Problem::HistoryNotImported {
        reason: "no room".into(),
    }));

    assert_eq!(dismiss_buttons(&mut window), 2);
}

#[gpui::test]
fn later_starts_show_no_tips(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);

    assert_eq!(dismiss_buttons(&mut window), 0);
    assert!(!has_noted_the_tips(&window));
}

#[gpui::test]
fn the_engine_learns_the_keyboard_layout(cx: &mut TestAppContext) {
    let window = WindowTester::open(SampleSetup::default(), cx);

    window
        .cx
        .update(|_, cx| follow_keyboard_layout(&window.application, cx));

    assert!(window.has_sent(|request| matches!(request, Request::UseKeyboardLayout(_))));
}

#[gpui::test]
fn later_starts_leave_the_history_alone(cx: &mut TestAppContext) {
    let window = WindowTester::open(SampleSetup::default(), cx);

    assert!(!window.has_sent(|request| *request == Request::ImportHistory));
}
