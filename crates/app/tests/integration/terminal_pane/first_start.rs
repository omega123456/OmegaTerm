use gpui::{Modifiers, TestAppContext, point, px};
use omegaterm_app::terminal_pane::first_start_tips::FirstStartFacts;
use omegaterm_engine::contract::requests::PaneRequest;

use super::pane_tester::PaneTester;

const DISMISS_BUTTON: gpui::Pixels = px(432.0);
const FIRST_TIP: gpui::Pixels = px(28.0);

fn facts() -> FirstStartFacts {
    FirstStartFacts {
        shell_name: "zsh".into(),
        has_copied_history: true,
        new_tab_keys: "Cmd+T".into(),
        split_right_keys: "Cmd+D".into(),
    }
}

fn latest_rows(tester: &PaneTester) -> Option<u16> {
    let requests = tester.take_requests().into_iter();
    requests
        .filter_map(|request| match request {
            PaneRequest::Resize(size) => Some(size.rows),
            _ => None,
        })
        .last()
}

#[gpui::test]
fn tips_take_room_until_the_first_command_runs(cx: &mut TestAppContext) {
    let mut tester = PaneTester::open(cx);
    let all_rows = latest_rows(&tester).unwrap();

    tester.update(|pane, cx| pane.show_tips(&facts(), cx));
    assert!(latest_rows(&tester).unwrap() < all_rows);

    tester.start_program();
    assert_eq!(latest_rows(&tester), Some(all_rows));
}

#[gpui::test]
fn each_tip_can_be_dismissed(cx: &mut TestAppContext) {
    let mut tester = PaneTester::open(cx);
    let all_rows = latest_rows(&tester).unwrap();
    tester.update(|pane, cx| pane.show_tips(&facts(), cx));
    latest_rows(&tester);

    let mut rows = Vec::new();
    for _ in 0..3 {
        let dismiss = point(DISMISS_BUTTON, FIRST_TIP);
        tester.cx.simulate_click(dismiss, Modifiers::none());
        tester.cx.run_until_parked();
        rows.extend(latest_rows(&tester));
    }

    assert_eq!(rows.len(), 3);
    assert!(rows.is_sorted());
    assert_eq!(rows.last(), Some(&all_rows));
}
