use alacritty_terminal::term::TermMode;
use omegaterm_engine::contract::input::{
    Key, KeyAction, KeyPress, KeyboardLayout, Modifiers, NamedKey,
};
use omegaterm_engine::contract::settings::OptionKey;
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::terminal::keys::option_key::acts_as_alt;
use omegaterm_engine::terminal::keys::{KeyEncoding, is_interrupt};

const NONE: Modifiers = Modifiers {
    control: false,
    alt: false,
    shift: false,
    command: false,
};
const CONTROL: Modifiers = Modifiers {
    control: true,
    ..NONE
};
const ALT: Modifiers = Modifiers { alt: true, ..NONE };
const SHIFT: Modifiers = Modifiers {
    shift: true,
    ..NONE
};
const COMMAND: Modifiers = Modifiers {
    command: true,
    ..NONE
};
const MAC: KeyEncoding = KeyEncoding {
    modes: TermMode::NONE,
    platform: Platform::Mac,
    option_acts_as_alt: true,
};
const WINDOWS: KeyEncoding = KeyEncoding {
    platform: Platform::Windows,
    ..MAC
};
const ENHANCED: KeyEncoding = KeyEncoding {
    modes: TermMode::DISAMBIGUATE_ESC_CODES,
    ..MAC
};

fn press(key: Key, modifiers: Modifiers) -> KeyPress {
    KeyPress {
        key,
        modifiers,
        produced_text: None,
        action: KeyAction::Press,
    }
}

fn typed(character: char, modifiers: Modifiers, text: &str) -> KeyPress {
    KeyPress {
        produced_text: Some(text.into()),
        ..press(Key::Character(character), modifiers)
    }
}

fn encoded(encoding: KeyEncoding, press: &KeyPress) -> String {
    let bytes = encoding.encode(press).unwrap_or_default();
    String::from_utf8(bytes).unwrap()
}

fn named(key: NamedKey, modifiers: Modifiers) -> KeyPress {
    press(Key::Named(key), modifiers)
}

#[test]
fn produced_text_wins_over_control_and_alt() {
    let both = Modifiers {
        control: true,
        alt: true,
        ..NONE
    };
    for encoding in [MAC, WINDOWS, ENHANCED] {
        assert_eq!(encoded(encoding, &typed('q', both, "@")), "@");
        assert_eq!(encoded(encoding, &typed('e', NONE, "é")), "é");
    }
}

#[test]
fn the_option_key_is_alt_or_types_characters() {
    let option_a = typed('a', ALT, "å");
    let characters = KeyEncoding {
        option_acts_as_alt: false,
        ..MAC
    };
    assert_eq!(encoded(MAC, &option_a), "\x1ba");
    assert_eq!(encoded(characters, &option_a), "å");
    assert_eq!(encoded(WINDOWS, &option_a), "å");
    assert_eq!(
        encoded(characters, &named(NamedKey::Left, ALT)),
        "\x1b[1;3D"
    );
}

#[test]
fn the_keyboard_layout_decides_about_the_option_key() {
    let layout = |name: &str| KeyboardLayout {
        system_name: name.into(),
    };
    let automatic = |name: &str| acts_as_alt(OptionKey::Automatic, Some(&layout(name)));
    assert!(automatic("com.apple.keylayout.US"));
    assert!(automatic("com.apple.keylayout.ABC"));
    assert!(!automatic("com.apple.keylayout.German"));
    assert!(!automatic("com.apple.keylayout.Hungarian"));
    assert!(!automatic("com.apple.keylayout.PolishPro"));
    assert!(!acts_as_alt(OptionKey::Automatic, None));
    assert!(acts_as_alt(OptionKey::Alt, None));
    assert!(!acts_as_alt(OptionKey::Characters, Some(&layout("US"))));
}

#[test]
fn control_with_a_character_gives_its_control_code() {
    let expected = [
        ('c', "\x03"),
        ('C', "\x03"),
        ('[', "\x1b"),
        ('2', "\0"),
        ('3', "\x1b"),
        ('4', "\x1c"),
        ('5', "\x1d"),
        ('6', "\x1e"),
        ('/', "\x1f"),
        ('8', "\x7f"),
        ('9', ""),
        ('é', ""),
    ];
    for (character, code) in expected {
        let press = press(Key::Character(character), CONTROL);
        assert_eq!(encoded(MAC, &press), code, "{character}");
    }
}

#[test]
fn named_keys_have_their_usual_codes() {
    let expected = [
        (named(NamedKey::Enter, NONE), "\r"),
        (named(NamedKey::Tab, NONE), "\t"),
        (named(NamedKey::Tab, SHIFT), "\x1b[Z"),
        (named(NamedKey::Space, NONE), " "),
        (named(NamedKey::Space, CONTROL), "\0"),
        (named(NamedKey::Escape, NONE), "\x1b"),
        (named(NamedKey::Backspace, NONE), "\x7f"),
        (named(NamedKey::Backspace, ALT), "\x1b\x7f"),
        (named(NamedKey::Backspace, CONTROL), "\x17"),
        (named(NamedKey::Up, NONE), "\x1b[A"),
        (named(NamedKey::Down, NONE), "\x1b[B"),
        (named(NamedKey::Right, CONTROL), "\x1b[1;5C"),
        (named(NamedKey::Home, SHIFT), "\x1b[1;2H"),
        (named(NamedKey::End, NONE), "\x1b[F"),
        (named(NamedKey::Insert, NONE), "\x1b[2~"),
        (named(NamedKey::Delete, CONTROL), "\x1b[3;5~"),
        (named(NamedKey::PageUp, NONE), "\x1b[5~"),
        (named(NamedKey::PageDown, NONE), "\x1b[6~"),
        (press(Key::Function(1), NONE), "\x1bOP"),
        (press(Key::Function(1), SHIFT), "\x1b[1;2P"),
        (press(Key::Function(2), NONE), "\x1bOQ"),
        (press(Key::Function(3), NONE), "\x1bOR"),
        (press(Key::Function(4), NONE), "\x1bOS"),
        (press(Key::Function(5), NONE), "\x1b[15~"),
        (press(Key::Function(6), NONE), "\x1b[17~"),
        (press(Key::Function(7), NONE), "\x1b[18~"),
        (press(Key::Function(8), NONE), "\x1b[19~"),
        (press(Key::Function(9), NONE), "\x1b[20~"),
        (press(Key::Function(10), NONE), "\x1b[21~"),
        (press(Key::Function(11), NONE), "\x1b[23~"),
        (press(Key::Function(12), NONE), "\x1b[24~"),
        (press(Key::Function(13), NONE), ""),
        (named(NamedKey::Left, COMMAND), ""),
    ];
    for (press, code) in expected {
        assert_eq!(encoded(MAC, &press), code, "{press:?}");
    }
}

#[test]
fn arrows_follow_the_application_cursor_mode() {
    let application = KeyEncoding {
        modes: TermMode::APP_CURSOR,
        ..MAC
    };
    assert_eq!(encoded(application, &named(NamedKey::Up, NONE)), "\x1bOA");
    assert_eq!(encoded(application, &named(NamedKey::Up, ALT)), "\x1b[1;3A");
}

#[test]
fn enhanced_programs_can_tell_modified_keys_apart() {
    let expected = [
        (named(NamedKey::Enter, SHIFT), "\x1b[13;2u"),
        (named(NamedKey::Enter, NONE), "\r"),
        (named(NamedKey::Tab, CONTROL), "\x1b[9;5u"),
        (named(NamedKey::Backspace, ALT), "\x1b[127;3u"),
        (named(NamedKey::Escape, NONE), "\x1b[27u"),
        (named(NamedKey::Space, SHIFT), " "),
        (named(NamedKey::Space, CONTROL), "\x1b[32;5u"),
        (named(NamedKey::Up, NONE), "\x1b[A"),
        (named(NamedKey::Up, SHIFT), "\x1b[1;2A"),
        (named(NamedKey::Delete, NONE), "\x1b[3~"),
        (press(Key::Function(3), NONE), "\x1b[13~"),
        (press(Key::Function(5), CONTROL), "\x1b[15;5~"),
        (press(Key::Character('C'), CONTROL), "\x1b[99;5u"),
        (typed('a', NONE, "a"), "a"),
    ];
    for (press, code) in expected {
        assert_eq!(encoded(ENHANCED, &press), code, "{press:?}");
    }
}

#[test]
fn pi_receives_text_on_press_and_repeat_but_not_release() {
    let pi = KeyEncoding {
        modes: TermMode::DISAMBIGUATE_ESC_CODES
            | TermMode::REPORT_EVENT_TYPES
            | TermMode::REPORT_ALTERNATE_KEYS,
        ..MAC
    };
    let typing_keys = [
        (typed('a', NONE, "a"), "a"),
        (typed('a', SHIFT, "A"), "A"),
        (named(NamedKey::Space, NONE), " "),
        (named(NamedKey::Enter, NONE), "\r"),
        (named(NamedKey::Tab, NONE), "\t"),
        (named(NamedKey::Backspace, NONE), "\x7f"),
    ];
    for (mut key, text) in typing_keys {
        assert_eq!(encoded(pi, &key), text);
        key.action = KeyAction::Repeat;
        assert_eq!(encoded(pi, &key), text);
        key.action = KeyAction::Release;
        assert_eq!(pi.encode(&key), None, "{key:?}");
    }
    let release = KeyPress {
        action: KeyAction::Release,
        ..named(NamedKey::Up, NONE)
    };
    assert_eq!(encoded(pi, &release), "\x1b[1;1:3A");
}

#[test]
fn programs_can_ask_for_every_detail_of_a_key() {
    let everything = KeyEncoding {
        modes: TermMode::KITTY_KEYBOARD_PROTOCOL,
        ..MAC
    };
    let release = KeyPress {
        action: KeyAction::Release,
        ..typed('a', NONE, "a")
    };
    let repeat = KeyPress {
        action: KeyAction::Repeat,
        ..typed('a', SHIFT, "A")
    };
    assert_eq!(encoded(everything, &typed('a', NONE, "a")), "\x1b[97;;97u");
    assert_eq!(encoded(everything, &repeat), "\x1b[97:65;2:2;65u");
    assert_eq!(encoded(everything, &release), "\x1b[97;1:3u");
    assert_eq!(encoded(ENHANCED, &release), "");
    assert_eq!(encoded(MAC, &release), "");
}

#[test]
fn windows_programs_get_modified_enter_as_a_key_event() {
    let shift_enter = encoded(WINDOWS, &named(NamedKey::Enter, SHIFT));
    assert_eq!(shift_enter, "\x1b[13;28;13;1;16;1_\x1b[13;28;13;0;16;1_");
    let control_space = encoded(WINDOWS, &named(NamedKey::Space, CONTROL));
    assert_eq!(control_space, "\x1b[32;57;0;1;8;1_\x1b[32;57;0;0;8;1_");
    assert_eq!(encoded(WINDOWS, &named(NamedKey::Enter, NONE)), "\r");
    assert_eq!(encoded(WINDOWS, &named(NamedKey::Tab, SHIFT)), "\x1b[Z");
    for key in [NamedKey::Tab, NamedKey::Backspace, NamedKey::Escape] {
        assert!(encoded(WINDOWS, &named(key, ALT)).ends_with(";0;2;1_"));
    }
    let control_c = press(Key::Character('c'), CONTROL);
    assert_eq!(encoded(WINDOWS, &control_c), "\x03");
}

#[test]
fn enhanced_windows_programs_can_tell_modified_enter_apart() {
    let enhanced = KeyEncoding {
        modes: TermMode::DISAMBIGUATE_ESC_CODES,
        ..WINDOWS
    };
    let expected = [
        (named(NamedKey::Enter, CONTROL), "\x1b[13;5u"),
        (named(NamedKey::Enter, SHIFT), "\x1b[13;2u"),
        (named(NamedKey::Backspace, CONTROL), "\x1b[127;5u"),
        (named(NamedKey::Enter, NONE), "\r"),
        (press(Key::Character('c'), CONTROL), "\x03"),
        (press(Key::Character('v'), ALT), "\x1bv"),
    ];
    for (key, text) in expected {
        assert_eq!(encoded(enhanced, &key), text, "{key:?}");
    }
}

#[test]
fn the_command_line_adds_a_line_with_shift_or_alt() {
    for encoding in [MAC, WINDOWS] {
        for modifiers in [SHIFT, ALT] {
            let keys = encoding.encode_for_fish(&named(NamedKey::Enter, modifiers));
            assert_eq!(keys.unwrap(), b"\x1b\r");
        }
        let keys = encoding.encode_for_fish(&named(NamedKey::Backspace, CONTROL));
        assert_eq!(keys.unwrap(), b"\x17");
    }
}

#[test]
fn only_escape_and_control_c_interrupt() {
    assert!(is_interrupt(&named(NamedKey::Escape, NONE)));
    assert!(is_interrupt(&press(Key::Character('c'), CONTROL)));
    assert!(!is_interrupt(&typed('c', NONE, "c")));
    assert!(!is_interrupt(&press(Key::Character('c'), COMMAND)));
}
