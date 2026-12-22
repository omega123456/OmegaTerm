use omegaterm_engine::contract::input::{Key, Modifiers, NamedKey};
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::KeyCombination;

const NONE: Modifiers = Modifiers {
    control: false,
    alt: false,
    shift: false,
    command: false,
};

fn tidied(text: &str, platform: Platform) -> Option<String> {
    KeyCombination::read(text, platform).map(|keys| keys.text(platform))
}

#[test]
fn keys_are_written_in_one_order_whatever_the_file_says() {
    assert_eq!(
        tidied("Shift + Option+Cmd+d", Platform::Mac).unwrap(),
        "Cmd+Option+Shift+D"
    );
    assert_eq!(
        tidied("Shift+Alt+Ctrl+Left", Platform::Windows).unwrap(),
        "Ctrl+Alt+Shift+Left"
    );
    assert_eq!(tidied("Win+Space", Platform::Windows).unwrap(), "Win+Space");
    assert_eq!(tidied("F12", Platform::Mac).unwrap(), "F12");
}

#[test]
fn the_plus_key_can_be_part_of_a_shortcut() {
    let plus = KeyCombination::read("Ctrl++", Platform::Windows).unwrap();

    assert_eq!(plus.key, Key::Character('+'));
    assert!(plus.modifiers.control);
    assert_eq!(plus.text(Platform::Windows), "Ctrl++");
}

#[test]
fn keys_of_other_keyboard_layouts_are_understood() {
    assert_eq!(tidied("Cmd+é", Platform::Mac).unwrap(), "Cmd+É");
    assert_eq!(tidied("Ctrl+ß", Platform::Windows).unwrap(), "Ctrl+ß");
}

#[test]
fn a_space_typed_as_text_is_the_space_key() {
    let keys = KeyCombination::new(NONE, Key::Character(' '));

    assert_eq!(keys.key, Key::Named(NamedKey::Space));
}

#[test]
fn text_that_names_no_keys_is_refused() {
    let unusable = [
        "", "Cmd+", "Hyper+D", "Cmd+F25", "Cmd+F0", "Cmd+Word", "Alt+D",
    ];

    for text in unusable {
        assert_eq!(tidied(text, Platform::Mac), None, "{text:?}");
    }
}

#[test]
fn keys_needed_for_typing_are_no_shortcuts() {
    let can_be_shortcut = |text| {
        KeyCombination::read(text, Platform::Mac)
            .unwrap()
            .can_be_shortcut()
    };

    assert!(!can_be_shortcut("D"));
    assert!(!can_be_shortcut("Shift+D"));
    assert!(!can_be_shortcut("Enter"));
    assert!(can_be_shortcut("F5"));
    assert!(can_be_shortcut("Option+D"));
}
