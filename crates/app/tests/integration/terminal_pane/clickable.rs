use gpui::TestAppContext;
use omegaterm_app::terminal_pane::first_start_tips::FirstStartFacts;
use omegaterm_engine::contract::snapshot::{Completion, CompletionList};

use crate::support::clickable::{Clickable, assert_all_show_that_they_can_be_clicked};

use super::pane_tester::PaneTester;
use super::snapshots::output_and_command_line;

fn pane_with_accessibility(cx: &mut TestAppContext) -> PaneTester {
    let mut tester = PaneTester::open(cx);
    tester.cx.simulate_accessibility_activation();
    tester
}

#[gpui::test]
fn the_buttons_of_the_find_bar_show_that_they_can_be_clicked(cx: &mut TestAppContext) {
    let mut tester = pane_with_accessibility(cx);
    let pane = tester.pane.clone();
    tester
        .cx
        .update(|window, cx| pane.update(cx, |pane, cx| pane.find(window, cx)));
    tester.cx.run_until_parked();

    let clickables = Clickable::all_in_window(&mut tester.cx);

    for name in ["Previous match", "Next match", "Close find"] {
        assert!(clickables.iter().any(|button| button.selector() == name));
    }
    assert_all_show_that_they_can_be_clicked(&clickables, &mut tester.cx);
}

#[gpui::test]
fn the_buttons_of_the_first_start_tips_show_that_they_can_be_clicked(cx: &mut TestAppContext) {
    let mut tester = pane_with_accessibility(cx);
    let facts = FirstStartFacts {
        shell_name: "zsh".into(),
        has_copied_history: true,
        new_tab_keys: "Cmd+T".into(),
        split_right_keys: "Cmd+D".into(),
    };
    tester.update(|pane, cx| pane.show_tips(&facts, cx));

    let clickables = Clickable::all_in_window(&mut tester.cx);

    assert_eq!(clickables.len(), 3);
    assert_all_show_that_they_can_be_clicked(&clickables, &mut tester.cx);
}

#[gpui::test]
fn the_completions_show_that_they_can_be_clicked(cx: &mut TestAppContext) {
    let mut tester = pane_with_accessibility(cx);
    let mut snapshot = output_and_command_line(&["output"], "git ch");
    let entries = ["checkout", "cherry", "check"].map(|name| Completion {
        text: name.into(),
        description: None,
    });
    snapshot.command_line.as_mut().unwrap().completions = Some(CompletionList {
        entries: entries.to_vec(),
        selected: Some(0),
        shared_prefix: "ch".into(),
    });
    tester.show(snapshot);

    let clickables = Clickable::all_in_window(&mut tester.cx);

    assert_eq!(clickables.len(), 3);
    assert_all_show_that_they_can_be_clicked(&clickables, &mut tester.cx);
}
