use omegaterm_engine::contract::shortcuts::ShortcutAction;

const ACTION_COUNT: usize = 35;

#[test]
fn there_are_thirty_five_shortcuts_with_names_in_snake_case() {
    let is_snake_case = |name: &str| {
        name.chars()
            .all(|character| character.is_ascii_lowercase() || character == '_')
    };

    assert_eq!(ShortcutAction::ALL.len(), ACTION_COUNT);
    assert!(
        ShortcutAction::ALL
            .iter()
            .all(|action| is_snake_case(action.name()))
    );
    assert_eq!(
        ShortcutAction::from_name("split_right"),
        Some(ShortcutAction::SplitRight)
    );
    assert_eq!(ShortcutAction::NextWaiting.to_string(), "next_waiting");
}
