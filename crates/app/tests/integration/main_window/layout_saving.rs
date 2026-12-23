use gpui::{TestAppContext, px, size};
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::layout::Layout;
use omegaterm_engine::contract::requests::{Request, VisiblePanes};

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::running_event;
use crate::support::window_tester::WindowTester;

fn last_saved_layout(window: &WindowTester<'_>) -> Layout {
    window
        .requests
        .all()
        .into_iter()
        .rev()
        .find_map(|request| match request {
            Request::SaveLayout(layout) => Some(layout),
            _ => None,
        })
        .unwrap()
}

#[gpui::test]
fn the_size_of_the_window_is_saved(cx: &mut TestAppContext) {
    let window = WindowTester::open(SampleSetup::default(), cx);

    window.cx.simulate_resize(size(px(900.0), px(500.0)));
    window.cx.run_until_parked();

    let saved = last_saved_layout(&window).window.unwrap();
    assert!((saved.width - 900.0).abs() < f64::EPSILON);
    assert!((saved.height - 500.0).abs() < f64::EPSILON);
}

#[gpui::test]
fn commands_and_titles_of_programs_are_never_saved(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.split_to_the_right();
    let pane = window.focused_pane();
    window.receive(running_event(pane, "login --password hunter2"));
    window.receive(Event::Pane {
        pane,
        event: PaneEvent::TitleChanged("hunter2 in the title".into()),
    });

    window.change(|application, cx| application.move_pane_to_own_tab(pane, cx));

    let saved = last_saved_layout(&window);
    assert_eq!(window.tab_names(), ["Terminal", "zsh"]);
    assert!(!format!("{saved:?}").contains("hunter2"));
}

#[gpui::test]
fn the_tab_bar_shrinks_by_itself_in_a_narrow_window(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    assert!(
        window
            .accessible("Splitter", "Resize the tab bar")
            .is_some()
    );

    window.cx.simulate_resize(size(px(600.0), px(500.0)));
    window.cx.run_until_parked();

    assert!(
        window
            .accessible("Splitter", "Resize the tab bar")
            .is_none()
    );
}

#[gpui::test]
fn the_engine_learns_which_panes_can_be_seen(cx: &mut TestAppContext) {
    let window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    let in_front = |is_app_in_front| {
        Request::ReportVisiblePanes(VisiblePanes {
            panes: vec![pane],
            is_app_in_front,
        })
    };
    assert!(window.has_sent(|request| *request == in_front(true)));

    window.cx.deactivate_window();
    window.cx.run_until_parked();

    assert!(window.has_sent(|request| *request == in_front(false)));
}
