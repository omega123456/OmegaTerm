use std::cell::Cell;

use gpui::{ClipboardItem, TestAppContext};
use omegaterm_app::actions::{ClipboardFormats, ClipboardInspection};
use omegaterm_app::application::questions::Answer;
use omegaterm_engine::contract::agents::{AgentDescription, AgentStatus};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::input::{
    Key, KeyAction, KeyPress, Modifiers, NamedKey, Paste, PasteStyle,
};
use omegaterm_engine::contract::requests::{PaneRequest, Request, SearchRequest};
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{claude, codex, event_of_agent, running_event};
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

const PLAIN_TEXT: ClipboardFormats = ClipboardFormats {
    has_plain_text: true,
    has_image: false,
    has_files: false,
};

fn simulate_clipboard(
    window: &mut WindowTester<'_>,
    formats: Option<ClipboardFormats>,
    changes_during_read: bool,
) {
    const COUNTER_READS_BEFORE_TEXT: u64 = 2;
    let number_of_looks = Cell::new(0);
    window.cx.update(|_, cx| {
        cx.set_global(ClipboardInspection {
            formats: Box::new(move || formats),
            change_count: Box::new(move || {
                let next_look = number_of_looks.get() + 1;
                number_of_looks.set(next_look);
                let after_text_read = next_look > COUNTER_READS_BEFORE_TEXT;
                Some(u64::from(after_text_read && changes_during_read))
            }),
        });
    });
}

fn pastes(window: &WindowTester<'_>) -> Vec<Request> {
    window
        .requests
        .all()
        .into_iter()
        .filter(|request| {
            matches!(
                request,
                Request::Pane {
                    request: PaneRequest::Paste(_),
                    ..
                }
            )
        })
        .collect()
}

fn control_v_presses(window: &WindowTester<'_>) -> Vec<PaneId> {
    window
        .requests
        .all()
        .into_iter()
        .filter_map(|request| match request {
            Request::Pane {
                pane,
                request: PaneRequest::PressKey(press),
            } if press.key == Key::Character('v')
                && press.action == KeyAction::Press
                && press.modifiers.control =>
            {
                Some(pane)
            }
            _ => None,
        })
        .collect()
}

fn paste_request(pane: PaneId, text: &str) -> Request {
    Request::Pane {
        pane,
        request: PaneRequest::Paste(Paste {
            text: text.into(),
            style: PasteStyle::KeepLines,
        }),
    }
}

fn try_control_paste(platform: Platform, cx: &mut TestAppContext) {
    let mut window = WindowTester::open(
        SampleSetup {
            platform,
            ..SampleSetup::default()
        },
        cx,
    );
    window.split_to_the_right();
    let focused = window.focused_pane();
    simulate_clipboard(&mut window, Some(PLAIN_TEXT), false);
    let text = "ordinary text";
    window
        .cx
        .write_to_clipboard(ClipboardItem::new_string(text.into()));
    window.press("ctrl-v");
    assert_eq!(pastes(&window), [paste_request(focused, text)]);

    let rich_text_with_plain_fallback = "árvíz 🚀";
    window
        .cx
        .write_to_clipboard(ClipboardItem::new_string_with_metadata(
            rich_text_with_plain_fallback.into(),
            "{\\rtf1}".into(),
        ));
    window.press("ctrl-v");
    assert_eq!(
        pastes(&window),
        [
            paste_request(focused, text),
            paste_request(focused, rich_text_with_plain_fallback)
        ]
    );
    assert!(control_v_presses(&window).is_empty());
}

#[gpui::test]
fn control_v_pastes_text_once_in_the_focused_pane_on_mac(cx: &mut TestAppContext) {
    try_control_paste(Platform::Mac, cx);
}

#[gpui::test]
fn control_v_pastes_text_once_in_the_focused_pane_on_windows(cx: &mut TestAppContext) {
    try_control_paste(Platform::Windows, cx);
}

struct DeclinedClipboard {
    formats: Option<ClipboardFormats>,
    text: Option<&'static str>,
    changes: bool,
}

fn declined_clipboards() -> [DeclinedClipboard; 8] {
    let images = ClipboardFormats {
        has_image: true,
        ..ClipboardFormats::default()
    };
    let plain_with_image = ClipboardFormats {
        has_image: true,
        ..PLAIN_TEXT
    };
    let plain_with_files = ClipboardFormats {
        has_files: true,
        ..PLAIN_TEXT
    };
    [
        DeclinedClipboard {
            formats: Some(images),
            text: None,
            changes: false,
        },
        DeclinedClipboard {
            formats: Some(plain_with_image),
            text: Some("image caption"),
            changes: false,
        },
        DeclinedClipboard {
            formats: Some(plain_with_files),
            text: Some("file name"),
            changes: false,
        },
        DeclinedClipboard {
            formats: Some(ClipboardFormats::default()),
            text: None,
            changes: false,
        },
        DeclinedClipboard {
            formats: Some(PLAIN_TEXT),
            text: Some(""),
            changes: false,
        },
        DeclinedClipboard {
            formats: None,
            text: Some("unreadable formats"),
            changes: false,
        },
        DeclinedClipboard {
            formats: Some(PLAIN_TEXT),
            text: None,
            changes: false,
        },
        DeclinedClipboard {
            formats: Some(PLAIN_TEXT),
            text: Some("changed text"),
            changes: true,
        },
    ]
}

fn try_declined_clipboards(platform: Platform, cx: &mut TestAppContext) {
    let mut window = WindowTester::open(
        SampleSetup {
            platform,
            ..SampleSetup::default()
        },
        cx,
    );
    let focused = window.focused_pane();
    for (sample_index, sample) in declined_clipboards().into_iter().enumerate() {
        simulate_clipboard(&mut window, sample.formats, sample.changes);
        let item = sample.text.map_or_else(
            || ClipboardItem {
                entries: Vec::new(),
            },
            |text| ClipboardItem::new_string(text.into()),
        );
        window.cx.write_to_clipboard(item);
        window.press("ctrl-v");
        assert_eq!(control_v_presses(&window), vec![focused; sample_index + 1]);
        assert!(pastes(&window).is_empty());
    }
}

#[gpui::test]
fn declined_control_v_pastes_pass_the_key_once_on_mac(cx: &mut TestAppContext) {
    try_declined_clipboards(Platform::Mac, cx);
}

#[gpui::test]
fn declined_control_v_pastes_pass_the_key_once_on_windows(cx: &mut TestAppContext) {
    try_declined_clipboards(Platform::Windows, cx);
}

fn try_control_paste_confirmation(platform: Platform, cx: &mut TestAppContext) {
    let mut window = WindowTester::open(
        SampleSetup {
            platform,
            ..SampleSetup::default()
        },
        cx,
    );
    let focused = window.focused_pane();
    window.receive(running_event(focused, "cat"));
    simulate_clipboard(&mut window, Some(PLAIN_TEXT), false);
    let text = "first line\nsecond line";
    window
        .cx
        .write_to_clipboard(ClipboardItem::new_string(text.into()));
    for answer in [
        Answer::Cancel,
        Answer::Confirm {
            is_choice_ticked: false,
        },
    ] {
        window.press("ctrl-v");
        assert!(
            window
                .accessible("AlertDialog", "Paste 2 lines into cat?")
                .is_some()
        );
        assert!(pastes(&window).is_empty());
        assert!(control_v_presses(&window).is_empty());
        window.change(|application, cx| application.answer(answer, cx));
    }
    assert_eq!(pastes(&window), [paste_request(focused, text)]);
}

#[gpui::test]
fn control_v_confirms_or_cancels_multiline_paste_on_mac(cx: &mut TestAppContext) {
    try_control_paste_confirmation(Platform::Mac, cx);
}

#[gpui::test]
fn control_v_confirms_or_cancels_multiline_paste_on_windows(cx: &mut TestAppContext) {
    try_control_paste_confirmation(Platform::Windows, cx);
}

struct AgentOnPlatform {
    agent: AgentDescription,
    platform: Platform,
}

fn keys_after_control_v_with_an_image(
    running: AgentOnPlatform,
    cx: &mut TestAppContext,
) -> Vec<Modifiers> {
    let mut window = WindowTester::open(
        SampleSetup {
            platform: running.platform,
            ..SampleSetup::default()
        },
        cx,
    );
    let pane = window.focused_pane();
    window.receive(event_of_agent(running.agent, pane, AgentStatus::Idle));
    let image = ClipboardFormats {
        has_image: true,
        ..ClipboardFormats::default()
    };
    simulate_clipboard(&mut window, Some(image), false);
    window.press("ctrl-v");
    assert!(pastes(&window).is_empty());
    modifiers_of_v_presses(&window)
}

fn modifiers_of_v_presses(window: &WindowTester<'_>) -> Vec<Modifiers> {
    window
        .requests
        .all()
        .into_iter()
        .filter_map(|request| match request {
            Request::Pane {
                request:
                    PaneRequest::PressKey(KeyPress {
                        key: Key::Character('v'),
                        action: KeyAction::Press,
                        modifiers,
                        ..
                    }),
                ..
            } => Some(modifiers),
            _ => None,
        })
        .collect()
}

const CONTROL_ONLY: Modifiers = Modifiers {
    control: true,
    alt: false,
    shift: false,
    command: false,
};
const ALT_ONLY: Modifiers = Modifiers {
    control: false,
    alt: true,
    shift: false,
    command: false,
};

#[gpui::test]
fn control_v_with_an_image_presses_alt_v_in_claude_code_on_windows(cx: &mut TestAppContext) {
    let running = AgentOnPlatform {
        agent: claude(),
        platform: Platform::Windows,
    };
    assert_eq!(keys_after_control_v_with_an_image(running, cx), [ALT_ONLY]);
}

#[gpui::test]
fn control_v_with_an_image_stays_control_v_in_claude_code_on_mac(cx: &mut TestAppContext) {
    let running = AgentOnPlatform {
        agent: claude(),
        platform: Platform::Mac,
    };
    assert_eq!(
        keys_after_control_v_with_an_image(running, cx),
        [CONTROL_ONLY]
    );
}

#[gpui::test]
fn control_v_with_an_image_stays_control_v_in_other_agents_on_windows(cx: &mut TestAppContext) {
    let running = AgentOnPlatform {
        agent: codex(),
        platform: Platform::Windows,
    };
    assert_eq!(
        keys_after_control_v_with_an_image(running, cx),
        [CONTROL_ONLY]
    );
}
