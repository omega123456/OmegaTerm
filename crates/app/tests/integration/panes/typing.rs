use gpui::{ClipboardItem, TestAppContext};
use omegaterm_app::application::questions::Answer;
use omegaterm_engine::contract::input::{Key, NamedKey, Paste, PasteStyle};
use omegaterm_engine::contract::requests::{PaneRequest, Request};
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

fn has_pressed(window: &WindowTester<'_>, key: Key) -> bool {
    let focused = window.focused_pane();
    window.has_sent(|request| {
        matches!(
            request,
            Request::Pane { pane, request: PaneRequest::PressKey(press) }
                if *pane == focused && press.key == key
        )
    })
}

fn has_pasted(window: &WindowTester<'_>, text: &str, style: PasteStyle) -> bool {
    let pasted = PaneRequest::Paste(Paste {
        text: text.into(),
        style,
    });
    window
        .has_sent(|request| matches!(request, Request::Pane { request, .. } if *request == pasted))
}

#[gpui::test]
fn keys_reach_the_focused_pane_including_the_tab_key(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);

    window.press("l tab enter");

    assert!(has_pressed(&window, Key::Character('l')));
    assert!(has_pressed(&window, Key::Named(NamedKey::Tab)));
    assert!(has_pressed(&window, Key::Named(NamedKey::Enter)));
    assert!(window.has_keyboard_on("Terminal"));
}

#[gpui::test]
fn a_click_on_a_pane_makes_it_the_focused_one(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let first_pane = window.focused_pane();
    window.split_to_the_right();

    window.click(&format!("pane-{first_pane}"));

    assert_eq!(window.focused_pane(), first_pane);
}

#[gpui::test]
fn pasting_several_lines_asks_first(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let text = "first line\nsecond line";
    window
        .cx
        .write_to_clipboard(ClipboardItem::new_string(text.into()));

    window.press_shortcut(ShortcutAction::Paste);
    assert!(
        window
            .accessible("AlertDialog", "Paste 2 lines into zsh?")
            .is_some()
    );
    assert!(!has_pasted(&window, text, PasteStyle::KeepLines));

    window.change(|application, cx| application.answer(Answer::Other, cx));
    assert!(has_pasted(&window, text, PasteStyle::OneLine));
}
