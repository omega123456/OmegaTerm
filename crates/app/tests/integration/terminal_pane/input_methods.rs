use gpui::{App, InputHandler as _, TestAppContext, Window};
use omegaterm_app::terminal_pane::text_input::PaneTextInput;
use omegaterm_engine::contract::requests::PaneRequest;

use super::pane_tester::PaneTester;
use super::snapshots::output_and_command_line;

struct InputMethodTester {
    tester: PaneTester,
}

impl InputMethodTester {
    fn open(cx: &mut TestAppContext) -> Self {
        let mut tester = PaneTester::open(cx);
        tester.show(output_and_command_line(&["output"], "echo "));
        tester.take_requests();
        Self { tester }
    }

    fn with_input<Answer>(
        &mut self,
        act: impl FnOnce(&mut PaneTextInput, &mut Window, &mut App) -> Answer,
    ) -> Answer {
        let mut input = PaneTextInput {
            pane: self.tester.pane.clone(),
        };
        let answer = self
            .tester
            .cx
            .update(|window, cx| act(&mut input, window, cx));
        self.tester.cx.run_until_parked();
        answer
    }

    fn compose(&mut self, text: &str) {
        self.with_input(|input, window, cx| {
            input.replace_and_mark_text_in_range(None, text, None, window, cx);
        });
    }

    fn enter(&mut self, text: &str) {
        self.with_input(|input, window, cx| input.replace_text_in_range(None, text, window, cx));
    }

    fn composed_length(&mut self) -> Option<usize> {
        self.with_input(|input, window, cx| input.marked_text_range(window, cx))
            .map(|range| range.len())
    }
}

#[gpui::test]
fn an_input_method_shows_its_text_and_sends_only_the_result(cx: &mut TestAppContext) {
    let mut method = InputMethodTester::open(cx);

    method.compose("に");
    method.compose("にほん");
    assert_eq!(method.composed_length(), Some(3));
    assert!(method.tester.take_requests().is_empty());

    method.enter("日本");
    assert_eq!(method.composed_length(), None);
    assert_eq!(
        method.tester.take_requests(),
        [PaneRequest::TypeText("日本".into())]
    );
}

#[gpui::test]
fn a_dead_key_and_a_letter_become_one_character(cx: &mut TestAppContext) {
    let mut method = InputMethodTester::open(cx);

    method.compose("´");
    method.enter("á");

    assert_eq!(
        method.tester.take_requests(),
        [PaneRequest::TypeText("á".into())]
    );
}

#[gpui::test]
fn a_cancelled_composition_sends_nothing(cx: &mut TestAppContext) {
    let mut method = InputMethodTester::open(cx);

    method.compose("abc");
    method.compose("");
    assert_eq!(method.composed_length(), None);

    method.compose("abc");
    method.with_input(|input, window, cx| input.unmark_text(window, cx));
    assert_eq!(method.composed_length(), None);
    assert!(method.tester.take_requests().is_empty());
}

#[gpui::test]
fn the_window_of_the_input_method_opens_at_the_cursor(cx: &mut TestAppContext) {
    let mut method = InputMethodTester::open(cx);
    let cursor = method.tester.cell(1, 5);
    let third_character = method.tester.cell(1, 9);

    method.compose("にほん");
    let bounds = |method: &mut InputMethodTester, position: usize| {
        method
            .with_input(|input, window, cx| {
                input.bounds_for_range(position..position + 1, window, cx)
            })
            .unwrap()
    };

    assert!(bounds(&mut method, 0).contains(&cursor));
    assert!(bounds(&mut method, 2).contains(&third_character));
}

#[gpui::test]
fn the_composed_text_can_be_read_back(cx: &mut TestAppContext) {
    let mut method = InputMethodTester::open(cx);
    method.compose("a日b");

    let read =
        method.with_input(|input, window, cx| input.text_for_range(1..3, &mut None, window, cx));

    assert_eq!(read.as_deref(), Some("日b"));
}
