use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::Colour;
use omegaterm_engine::contract::problems::SettingsProblem;
use omegaterm_engine::contract::prompt::{PromptColour, PromptPart};
use omegaterm_engine::contract::settings::{CursorShape, Settings, ThemeName};
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use super::support::{has_same_number, read, read_after};

const FOUR_MISTAKES: &str = r##"theme = "Nord"
# The next line has a typing mistake.
fontsize = 15
ligatures = "yes"
opacity = 80

[colors]
accent = "#7dcfff"
fish_color_error = "red"

[shortcuts.mac]
split_right = "D"
zoom = "Cmd+Shift+M"
"##;

fn problem(line: usize, message: &str) -> SettingsProblem {
    SettingsProblem {
        line: Some(line),
        message: message.into(),
    }
}

fn messages_of(text: &str) -> Vec<String> {
    read(text)
        .problems
        .iter()
        .map(|problem| format!("{}: {}", problem.line.unwrap_or_default(), problem.message))
        .collect()
}

#[test]
fn four_mistakes_give_four_problems_on_their_lines() {
    assert_eq!(
        read(FOUR_MISTAKES).problems,
        [
            problem(
                3,
                "There is no setting called \"fontsize\". Did you mean \"font_size\"?"
            ),
            problem(4, "\"ligatures\" can be true or false. It stays true."),
            problem(
                9,
                "\"fish_color_error\" needs a colour like \"#7dcfff\". It keeps its last value."
            ),
            problem(
                12,
                "\"split_right\" needs keys like \"Cmd+D\". It keeps its last value."
            ),
        ]
    );
}

#[test]
fn every_line_without_a_mistake_applies() {
    let settings = read(FOUR_MISTAKES).settings;

    assert_eq!(settings.look.theme, ThemeName::Nord);
    assert_eq!(settings.look.opacity, 80);
    assert_eq!(
        settings.colors.get(&ColourRole::Accent),
        Some(&Colour::from_hex(0x7dcfff))
    );
    assert!(settings.shortcuts[Platform::Mac].contains_key(&ShortcutAction::Zoom));
}

#[test]
fn a_wrong_line_keeps_the_last_working_value() {
    let working = read(
        "cursor = \"hollow\"\nfont_size = 18\n[colors]\naccent = \"#010203\"\n[shortcuts.mac]\nzoom = \"\"\n",
    )
    .settings;

    let mistaken = read_after(
        "cursor = \"round\"\nfont_size = 99\n[colors]\naccent = 5\n[shortcuts.mac]\nzoom = \"Cmd\"\n",
        &working,
    );

    assert_eq!(mistaken.settings, working);
    assert_eq!(mistaken.problems.len(), 4);
}

#[test]
fn a_removed_line_brings_the_default_back() {
    let working = read("cursor = \"hollow\"\n[colors]\naccent = \"#010203\"\n").settings;

    assert_eq!(read_after("", &working).settings, Settings::default());
}

#[test]
fn a_wrong_choice_names_the_possible_ones() {
    assert_eq!(
        messages_of(
            "cursor = \"round\"\nfont_size = 99\nopacity = 5.5\nfont_family = \"\"\n[general]\nshell_mac = \"cmd\"\nshell_windows = \"zsh\"\n[terminal]\nscrollback_lines = -1\n"
        ),
        [
            "1: \"cursor\" can be bar, block, underline, hollow. It stays \"bar\".",
            "2: \"font_size\" can be a number from 9 to 24. It stays 13.",
            "3: \"opacity\" can be a whole number from 40 to 100. It stays 100.",
            "4: \"font_family\" can be a name in quotes. It stays \"JetBrains Mono\".",
            "6: \"shell_mac\" can be zsh, bash, fish. It stays \"zsh\".",
            "7: \"shell_windows\" can be powershell, pwsh, cmd, git_bash, or wsl: followed by a distribution. It stays \"powershell\".",
            "9: \"scrollback_lines\" can be a whole number, 0 or more. It stays 10000.",
        ]
    );
}

#[test]
fn lines_that_are_no_toml_are_reported_and_the_others_apply() {
    let read = read(
        "theme = Nord\nwhat is this\ncursor = \"block\"\ncursor = \"bar\"\n[mouse\ncopy_on_select = false\n",
    );
    let messages: Vec<&str> = read
        .problems
        .iter()
        .map(|problem| problem.message.as_str())
        .collect();

    assert_eq!(
        messages,
        [
            "The value of \"theme\" can't be read. Put text in quotes. It stays \"Tokyo Night\".",
            "\"what is this\" isn't a setting. Write it as name = value.",
            "\"cursor\" is already set above.",
            "\"[mouse\" isn't a section. Write it as [name].",
        ]
    );
    assert_eq!(
        read.problems
            .iter()
            .filter_map(|problem| problem.line)
            .collect::<Vec<_>>(),
        [1, 2, 4, 5]
    );
    assert_eq!(read.settings.look.cursor, CursorShape::Block);
}

#[test]
fn sections_with_a_wrong_name_or_place_are_reported() {
    assert_eq!(
        messages_of(
            "general = 5\n[colours]\naccent = \"#000000\"\n[shortcuts]\nzoom = \"Cmd+M\"\n[mouse]\n[mouse]\n"
        ),
        [
            "1: \"general\" is a section. Write it as [general].",
            "2: There is no section called \"colours\". Did you mean \"colors\"?",
            "5: \"zoom\" belongs under [shortcuts.mac] or [shortcuts.windows].",
            "7: [mouse] is already above. Put its settings there.",
        ]
    );
}

#[test]
fn a_time_limit_for_command_alerts_outside_its_range_is_refused() {
    let refusal = "\"commands_from_seconds\" can be a whole number from 1 to 3600. It stays 30.";
    for seconds in [0, 3601] {
        let text = format!("[alerts]\ncommands_from_seconds = {seconds}\n");
        assert_eq!(messages_of(&text), [format!("2: {refusal}")]);
    }
}

#[test]
fn mistakes_in_the_prompt_name_what_is_possible() {
    let parts = "username, folder, branch, changes, exit, time, clock";
    let usual_order = r#"["username", "folder", "branch", "changes", "exit", "time", "clock"]"#;
    assert_eq!(
        messages_of(
            r#"[prompt]
parts = ["folder", "weather"]
hidden = ["clock", "clock"]
lines = "three"
symbol = "abcd"
folder = 5
time_from_seconds = 3601
symbl = "$"
"#
        ),
        [
            format!(
                "2: \"parts\" can be a list with each of these once at most: {parts}. It stays {usual_order}."
            ),
            format!(
                "3: \"hidden\" can be a list with each of these once at most: {parts}. It stays [\"clock\"]."
            ),
            "4: \"lines\" can be two, one. It stays \"two\".".into(),
            "5: \"symbol\" can be up to 3 characters in quotes, without control characters. It stays \"❯\".".into(),
            "6: \"folder\" can be when_needed, always, name. It stays \"when_needed\".".into(),
            "7: \"time_from_seconds\" can be a whole number from 0 to 3600. It stays 3.".into(),
            "8: There is no setting called \"symbl\". Did you mean \"symbol\"?".into(),
        ]
    );
}

#[test]
fn mistakes_in_the_colours_of_the_prompt_are_reported() {
    assert_eq!(
        messages_of(
            "[prompt.colors]\nfoldr = \"blue\"\nbranch = \"pink\"\n[prompt.colours]\nclock = \"red\"\n"
        ),
        [
            "2: There is no part of the prompt called \"foldr\". Did you mean \"folder\"?",
            "3: \"branch\" needs one of foreground, quiet_text, red, yellow, green, cyan, blue, magenta. It keeps its last value.",
            "4: There is no section called \"colours\". Did you mean \"colors\"?",
        ]
    );
    assert_eq!(
        messages_of("[prompt]\ncolors = \"blue\"\n"),
        ["2: \"colors\" is a section. Write it as [prompt.colors]."]
    );
}

#[test]
fn a_symbol_can_be_empty_but_not_a_control_character() {
    let symbol_in = |text: &str| read(text).settings.prompt.symbol.to_string();
    assert_eq!(symbol_in("[prompt]\nsymbol = \"\"\n"), "");
    assert_eq!(symbol_in("[prompt]\nsymbol = \">>>\"\n"), ">>>");
    assert_eq!(symbol_in("[prompt]\nsymbol = \"\\u001b\"\n"), "❯");
}

#[test]
fn parts_missing_from_the_file_get_their_default_place() {
    let order_in = |text: &str| read(text).settings.prompt.parts.parts().to_vec();
    assert_eq!(
        order_in("[prompt]\nparts = [\"exit\", \"folder\"]\n"),
        [
            PromptPart::Username,
            PromptPart::Exit,
            PromptPart::Time,
            PromptPart::Clock,
            PromptPart::Folder,
            PromptPart::Branch,
            PromptPart::Changes,
        ]
    );
    assert_eq!(order_in("[prompt]\nparts = []\n"), PromptPart::ALL);
}

#[test]
fn a_mistake_in_the_prompt_keeps_the_last_working_prompt() {
    let working = read("[prompt]\nlines = \"one\"\n[prompt.colors]\nclock = \"red\"\n").settings;
    assert_eq!(
        working.prompt.colors.get(&PromptPart::Clock),
        Some(&PromptColour::Red)
    );

    let mistaken = read_after(
        "[prompt]\nlines = 1\n[prompt.colors]\nclock = 1\n",
        &working,
    );

    assert_eq!(mistaken.settings, working);
    assert_eq!(mistaken.problems.len(), 2);
}

#[test]
fn a_misspelled_section_does_not_reset_its_settings() {
    let working = read("[mouse]\ncopy_on_select = false\n").settings;

    let misspelled = read_after("[muose]\ncopy_on_select = false\n", &working);

    assert_eq!(misspelled.settings, working);
    assert_eq!(misspelled.problems.len(), 1);
}

#[test]
fn an_unlikely_name_gets_no_suggestion() {
    assert_eq!(
        messages_of("bananas = 1\n"),
        ["1: There is no setting called \"bananas\"."]
    );
}

#[test]
fn keys_used_twice_are_reported() {
    assert_eq!(
        messages_of("[shortcuts.mac]\nzoom = \"Cmd+D\"\n"),
        ["2: \"Split right\" and \"Zoom pane, and back\" share Cmd+D."]
    );
}

#[test]
fn whole_and_decimal_numbers_are_both_fine() {
    let read = read("font_size = 15\nline_height = 2\n");

    assert!(read.problems.is_empty());
    assert!(has_same_number(read.settings.look.font_size, 15.0));
    assert!(has_same_number(read.settings.look.line_height, 2.0));
}

#[test]
fn misspelled_colours_and_shortcuts_get_suggestions_too() {
    assert_eq!(
        messages_of(
            "[colors]\nacent = \"#000000\"\n[shortcuts.mac]\nsplit_rihgt = \"Cmd+M\"\n[shortcuts.windows]\nzoom = \"M\"\n"
        ),
        [
            "2: There is no colour called \"acent\". Did you mean \"accent\"?",
            "4: There is no shortcut called \"split_rihgt\". Did you mean \"split_right\"?",
            "6: \"zoom\" needs keys like \"Ctrl+Shift+Enter\". It keeps its last value.",
        ]
    );
}

#[test]
fn a_shortcut_without_default_keys_gets_the_keys_of_another_as_an_example() {
    assert_eq!(
        messages_of("[shortcuts.mac]\ntake_snapshot = \"M\"\n"),
        ["2: \"take_snapshot\" needs keys like \"Cmd+D\". It keeps its last value."]
    );
}

#[test]
fn a_shortcut_with_option_or_alt_is_accepted_and_shift_alone_is_not() {
    let accepted = "[shortcuts.mac]\nzoom = \"Option+T\"\n[shortcuts.windows]\nzoom = \"Alt+T\"\n";
    assert!(messages_of(accepted).is_empty());

    let refused = "[shortcuts.mac]\nzoom = \"Shift+T\"\nfind = \"T\"\n";
    assert_eq!(messages_of(refused).len(), 2);
}

#[test]
fn a_folder_for_worktrees_that_leads_nowhere_is_reported() {
    assert_eq!(
        messages_of("[general]\nworktree_folder = \"../copies\"\n"),
        [
            "2: \"worktree_folder\" can be a folder in quotes, such as ~/.worktrees/$project. It stays \"~/.worktrees/$project\"."
        ]
    );
}
