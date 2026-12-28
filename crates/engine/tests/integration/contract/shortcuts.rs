use omegaterm_engine::contract::shortcuts::ShortcutAction;

const ACTION_COUNT: usize = 39;

#[test]
fn all_shortcut_names_use_snake_case() {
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
    assert_eq!(ShortcutAction::AgentOverview.to_string(), "agent_overview");
    assert_eq!(ShortcutAction::FindNext.to_string(), "find_next");
    assert_eq!(ShortcutAction::FindPrevious.to_string(), "find_previous");
}
