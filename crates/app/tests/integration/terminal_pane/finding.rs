use gpui::{Modifiers, TestAppContext, point, px};
use omegaterm_engine::contract::requests::{PaneRequest, SearchRequest};

use super::pane_tester::PaneTester;
use super::snapshots::output;

const BAR_MIDDLE: gpui::Pixels = px(16.0);
const CLOSE_BUTTON_FROM_RIGHT: gpui::Pixels = px(16.0);
const NEXT_BUTTON_FROM_RIGHT: gpui::Pixels = px(44.0);
const PREVIOUS_BUTTON_FROM_RIGHT: gpui::Pixels = px(72.0);

fn tester_with_open_bar(cx: &mut TestAppContext) -> PaneTester {
    let mut tester = PaneTester::open(cx);
    tester.show(output(&["one error", "another error"]));
    open_bar(&mut tester);
    tester.take_requests();
    tester
}

fn open_bar(tester: &mut PaneTester) {
    let pane = tester.pane.clone();
    tester
        .cx
        .update(|window, cx| pane.update(cx, |pane, cx| pane.find(window, cx)));
    tester.cx.run_until_parked();
}

fn searches(tester: &PaneTester) -> Vec<SearchRequest> {
    let requests = tester.take_requests().into_iter();
    requests
        .filter_map(|request| match request {
            PaneRequest::Search(search) => Some(search),
            _ => None,
        })
        .collect()
}

fn click_button(tester: &mut PaneTester, from_right: gpui::Pixels) {
    let width = tester.cx.update(|window, _cx| window.viewport_size().width);
    let position = point(width - from_right, BAR_MIDDLE);
    tester.cx.simulate_click(position, Modifiers::none());
    tester.cx.run_until_parked();
}

#[gpui::test]
fn typing_in_the_find_bar_searches_instead_of_reaching_the_shell(cx: &mut TestAppContext) {
    let mut tester = tester_with_open_bar(cx);

    tester.cx.simulate_input("er");

    let requests = tester.take_requests();
    let search = |text: &str| PaneRequest::Search(SearchRequest::Start(text.into()));
    assert_eq!(requests, [search("e"), search("er")]);
}

#[gpui::test]
fn enter_goes_to_the_next_match_and_shift_enter_back(cx: &mut TestAppContext) {
    let mut tester = tester_with_open_bar(cx);
    tester.cx.simulate_input("e");
    searches(&tester);

    tester.cx.simulate_keystrokes("enter shift-enter");

    assert_eq!(
        searches(&tester),
        [SearchRequest::GoToNext, SearchRequest::GoToPrevious]
    );
}

#[gpui::test]
fn escape_closes_the_find_bar_and_gives_the_keyboard_back(cx: &mut TestAppContext) {
    let mut tester = tester_with_open_bar(cx);

    tester.cx.simulate_keystrokes("escape");

    assert_eq!(searches(&tester), [SearchRequest::Stop]);
    assert!(!tester.update(|pane, _cx| pane.is_finding()));
    tester.cx.simulate_input("a");
    assert!(matches!(
        tester.take_requests().as_slice(),
        [PaneRequest::PressKey(_)]
    ));
}

#[gpui::test]
fn the_buttons_of_the_find_bar_work(cx: &mut TestAppContext) {
    let mut tester = tester_with_open_bar(cx);

    click_button(&mut tester, NEXT_BUTTON_FROM_RIGHT);
    click_button(&mut tester, PREVIOUS_BUTTON_FROM_RIGHT);
    click_button(&mut tester, CLOSE_BUTTON_FROM_RIGHT);

    assert_eq!(
        searches(&tester),
        [
            SearchRequest::GoToNext,
            SearchRequest::GoToPrevious,
            SearchRequest::Stop,
        ]
    );
}

#[gpui::test]
fn an_empty_find_field_ends_the_search(cx: &mut TestAppContext) {
    let mut tester = tester_with_open_bar(cx);
    tester.cx.simulate_input("e");
    searches(&tester);

    tester.cx.simulate_keystrokes("backspace");

    assert_eq!(searches(&tester), [SearchRequest::Stop]);
}

#[gpui::test]
fn the_open_find_bar_leaves_fewer_rows_for_the_terminal(cx: &mut TestAppContext) {
    let mut tester = PaneTester::open(cx);
    let rows = |tester: &PaneTester| {
        let requests = tester.take_requests().into_iter();
        let sizes = requests.filter_map(|request| match request {
            PaneRequest::Resize(size) => Some(size.rows),
            _ => None,
        });
        sizes.last().unwrap()
    };
    let rows_before = rows(&tester);

    open_bar(&mut tester);

    assert!(rows(&tester) < rows_before);
}
