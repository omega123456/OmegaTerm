use gpui::{KeyUpEvent, Keystroke, Modifiers, TestAppContext};
use omegaterm_engine::contract::input::{
    Key, KeyAction, KeyPress, Modifiers as HeldKeys, NamedKey,
};
use omegaterm_engine::contract::requests::{PaneRequest, SelectionRequest};
use omegaterm_engine::contract::settings::{OptionKey, Settings};
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::snapshot::CellRange;

use super::pane_tester::{PaneTester, output_point};
use super::snapshots::output;

fn key_with_text(character: char, text: &str) -> KeyPress {
    KeyPress {
        key: Key::Character(character),
        modifiers: HeldKeys::default(),
        produced_text: Some(text.into()),
        action: KeyAction::Press,
    }
}

fn named_key(name: NamedKey) -> KeyPress {
    KeyPress {
        key: Key::Named(name),
        modifiers: HeldKeys::default(),
        produced_text: None,
        action: KeyAction::Press,
    }
}

fn keystroke(key: &str, text: Option<&str>, modifiers: Modifiers) -> Keystroke {
    Keystroke {
        key: key.into(),
        key_char: text.map(String::from),
        modifiers,
    }
}

fn open_quiet(cx: &mut TestAppContext) -> PaneTester {
    let tester = PaneTester::open(cx);
    tester.take_requests();
    tester
}

#[gpui::test]
fn a_letter_is_sent_as_a_key_with_its_text(cx: &mut TestAppContext) {
    let mut tester = open_quiet(cx);

    tester.cx.simulate_input("aé\\");

    let expected = [("a", 'a'), ("é", 'é'), ("\\", '\\')]
        .map(|(text, character)| PaneRequest::PressKey(key_with_text(character, text)));
    assert_eq!(tester.take_requests(), expected);
}

#[gpui::test]
fn keys_without_text_keep_their_modifiers(cx: &mut TestAppContext) {
    let mut tester = open_quiet(cx);

    tester.cx.simulate_keystrokes("up f5 ctrl-r shift-tab");

    let control = HeldKeys {
        control: true,
        ..HeldKeys::default()
    };
    let shift = HeldKeys {
        shift: true,
        ..HeldKeys::default()
    };
    let expected = [
        named_key(NamedKey::Up),
        KeyPress {
            key: Key::Function(5),
            ..named_key(NamedKey::Up)
        },
        KeyPress {
            key: Key::Character('r'),
            modifiers: control,
            ..named_key(NamedKey::Up)
        },
        KeyPress {
            modifiers: shift,
            ..named_key(NamedKey::Tab)
        },
    ]
    .map(PaneRequest::PressKey);
    assert_eq!(tester.take_requests(), expected);
}

#[gpui::test]
fn a_key_that_is_let_go_is_told_too(cx: &mut TestAppContext) {
    let mut tester = open_quiet(cx);

    tester.cx.simulate_event(KeyUpEvent {
        keystroke: keystroke("escape", None, Modifiers::none()),
    });

    let release = KeyPress {
        action: KeyAction::Release,
        ..named_key(NamedKey::Escape)
    };
    assert_eq!(tester.take_requests(), [PaneRequest::PressKey(release)]);
}

#[gpui::test]
fn keys_with_command_or_windows_stay_with_the_window(cx: &mut TestAppContext) {
    let mut tester = open_quiet(cx);

    tester.press_key(keystroke("t", None, Modifiers::command()));

    assert!(tester.take_requests().is_empty());
}

#[gpui::test]
fn characters_typed_with_option_are_text_unless_option_acts_as_alt(cx: &mut TestAppContext) {
    let mut settings = Settings::default();
    settings.terminal.option_key = OptionKey::Characters;
    let mut tester = PaneTester::open_with(settings.clone(), cx);
    let backslash = || keystroke("7", Some("\\"), Modifiers::alt());
    let types_text = |tester: &mut PaneTester| {
        tester.take_requests();
        tester.press_key(backslash());
        tester.take_requests().is_empty()
    };

    assert_eq!(
        types_text(&mut tester),
        Platform::current() == Platform::Mac
    );

    settings.terminal.option_key = OptionKey::Alt;
    tester.use_settings(&settings);
    assert!(!types_text(&mut tester));
}

#[gpui::test]
fn a_character_that_needs_control_and_alt_is_text(cx: &mut TestAppContext) {
    let mut tester = open_quiet(cx);
    let alt_gr = Modifiers {
        control: true,
        alt: true,
        ..Modifiers::none()
    };

    tester.cx.simulate_event(gpui::KeyDownEvent {
        keystroke: keystroke("q", Some("\\"), alt_gr),
        is_held: false,
        prefer_character_input: true,
    });

    assert!(tester.take_requests().is_empty());
}

#[gpui::test]
fn control_c_copies_a_selection_on_windows_when_allowed(cx: &mut TestAppContext) {
    let mut tester = PaneTester::open(cx);
    let mut settings = Settings::default();
    settings.mouse.ctrl_c_copies = true;
    tester.use_settings(&settings);
    let mut snapshot = output(&["selected"]);
    snapshot.selection = Some(CellRange {
        first: output_point(0, 0),
        last: output_point(0, 3),
    });
    tester.show(snapshot);
    tester.take_requests();

    tester.cx.simulate_keystrokes("ctrl-c");

    let copies = [
        PaneRequest::CopySelection,
        PaneRequest::Select(SelectionRequest::Clear),
    ];
    let is_copied = tester.take_requests() == copies;
    assert_eq!(is_copied, Platform::current() == Platform::Windows);
}
