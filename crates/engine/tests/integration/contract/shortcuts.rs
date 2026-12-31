use omegaterm_engine::contract::shortcuts::ShortcutAction;

const ACTION_COUNT: usize = 51;
const COUNT_BEFORE_MENU_COMMANDS: usize = 39;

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

#[test]
fn commands_from_the_menus_and_the_palette_are_added_at_the_end() {
    let names: Vec<&str> = ShortcutAction::ALL
        .iter()
        .skip(COUNT_BEFORE_MENU_COMMANDS)
        .map(|action| action.name())
        .collect();

    assert_eq!(
        names,
        [
            "new_worktree",
            "split_right_in_worktree",
            "split_down_in_worktree",
            "clean_up_worktrees",
            "close_pane_and_remove_worktree",
            "move_pane_to_own_tab",
            "new_group",
            "move_tab_to_new_group",
            "command_palette",
            "split_right_here",
            "split_down_here",
            "scroll_to_bottom",
        ]
    );
}
