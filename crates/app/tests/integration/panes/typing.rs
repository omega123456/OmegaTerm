use gpui::{ClipboardItem, TestAppContext};
use omegaterm_app::application::questions::Answer;
use omegaterm_engine::contract::input::{Key, NamedKey, Paste, PasteStyle};
use omegaterm_engine::contract::requests::{PaneRequest, Request, SearchRequest};
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::running_event;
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

    window.press("l tab shift-tab ctrl-c enter");

    assert!(has_pressed(&window, Key::Character('l')));
    assert!(has_pressed(&window, Key::Named(NamedKey::Tab)));
    assert!(has_pressed(&window, Key::Character('c')));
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
fn the_find_shortcut_searches_the_focused_pane(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();

    window.press_shortcut(ShortcutAction::Find);
    assert!(window.has_keyboard_on("Find in this pane"));
    window.press("g");

    let search = PaneRequest::Search(SearchRequest::Start("g".into()));
    let wanted = Request::Pane {
        pane,
        request: search,
    };
    assert!(window.has_sent(|request| *request == wanted));
}

#[gpui::test]
fn a_click_into_the_find_bar_makes_its_pane_the_focused_one(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let first_pane = window.focused_pane();
    window.press_shortcut(ShortcutAction::Find);
    window.split_to_the_right();
    assert_ne!(window.focused_pane(), first_pane);

    window.click("find-bar");

    assert_eq!(window.focused_pane(), first_pane);
}

#[gpui::test]
fn pasting_several_lines_asks_first(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    window.receive(running_event(pane, "cat"));
    let text = "first line\nsecond line";
    window
        .cx
        .write_to_clipboard(ClipboardItem::new_string(text.into()));

    window.press_shortcut(ShortcutAction::Paste);
    assert!(
        window
            .accessible("AlertDialog", "Paste 2 lines into cat?")
            .is_some()
    );
    assert!(!has_pasted(&window, text, PasteStyle::KeepLines));

    window.change(|application, cx| application.answer(Answer::Other, cx));
    assert!(has_pasted(&window, text, PasteStyle::OneLine));
}
