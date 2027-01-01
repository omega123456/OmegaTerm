use std::collections::BTreeSet;

use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::Colour;
use omegaterm_engine::contract::input::{Key, Modifiers};
use omegaterm_engine::contract::prompt::{
    FolderStyle, PromptColour, PromptLines, PromptOrder, PromptPart, PromptPartColour,
    PromptPartShown, PromptSymbol,
};
use omegaterm_engine::contract::settings::{
    AlertSound, ColourChange, CursorShape, NewAgents, OptionKey, RightClick, SettingChange,
    Settings, SettingsRequest, ShortcutChange, ShortcutKeys, TabRows, ThemeName, UpdateChecks,
};
use omegaterm_engine::contract::shells::{Platform, ShellId};
use omegaterm_engine::contract::shortcuts::{KeyCombination, ShortcutAction};
use omegaterm_engine::contract::worktrees::WorktreeFolder;
use omegaterm_engine::settings::entries::entries_of;

use super::support::{Home, read};

const COMMENTED_AND_REORDERED: &str = r##"# My settings. Please keep my notes!

cursor = "block"     # easier to see
theme = 'Mocha'
"font_size" = 14.5

[mouse]
# Pasting with the right button is too easy to do by accident.
right_click = "menu"
copy_on_select = false   # I copy by hand

[plans]
later = ["not", "a", "setting"]   # omegaTerm doesn't know this

[colors]
# Softer than the theme's own colours
fish_color_command = "#aabbcc"
accent   =   "#ddeeff"

[general]
shell_mac = "bash"
favourite_editor = "vim"
ask_before_stopping = false

[prompt]
parts = [
  "folder", # where I am
  "username",
  "branch", "changes",
  "exit", "time",
  "clock", # last
]
symbol = '$' # as in bash

[prompt.colors]
folder = "blue" # like ls

[shortcuts.windows]
zoom = "Alt+Shift+M" # M for maximise
copy = ""

[shortcuts.mac]
zoom = "Cmd+Shift+M"
"##;

fn colour(role: ColourRole, colour: Option<Colour>) -> SettingChange {
    SettingChange::Colour(ColourChange { role, colour })
}

fn shortcut(action: ShortcutAction, keys: ShortcutKeys) -> SettingChange {
    SettingChange::Shortcut(ShortcutChange {
        platform: Platform::Mac,
        action,
        keys,
    })
}

fn command_and(character: char) -> KeyCombination {
    let modifiers = Modifiers {
        command: true,
        ..Modifiers::default()
    };
    KeyCombination::new(modifiers, Key::Character(character))
}

fn a_change_of_every_plain_setting() -> Vec<SettingChange> {
    vec![
        SettingChange::Theme(ThemeName::HighContrast),
        SettingChange::FollowSystem(true),
        SettingChange::FontFamily("Fira \"Code\"".into()),
        SettingChange::FontSize(11.5),
        SettingChange::LineHeight(1.35),
        SettingChange::Ligatures(false),
        SettingChange::Blur(false),
        SettingChange::Cursor(CursorShape::Hollow),
        SettingChange::Opacity(85),
        SettingChange::PanePadding(4),
        SettingChange::TabRows(TabRows::OneLine),
        SettingChange::AppZoom(150),
        SettingChange::DefaultShell(ShellId::Fish),
        SettingChange::DefaultShell(ShellId::Wsl("Ubuntu".into())),
        SettingChange::ShellPrompt(true),
        SettingChange::SshCommandLine(false),
        SettingChange::SudoCommandLine(false),
        SettingChange::AskBeforeStopping(true),
        SettingChange::UpdateChecks(UpdateChecks::FiveHours),
        SettingChange::WorktreeFolder(
            WorktreeFolder::try_from(".claude/worktrees".to_owned()).unwrap(),
        ),
        SettingChange::ResumeAgents(false),
        SettingChange::NewAgents(NewAgents::RightOfTab),
        SettingChange::ScrollbackLines(5000),
        SettingChange::OptionKey(OptionKey::Characters),
        SettingChange::DailyAgentRules(false),
        SettingChange::FullScreenFunctionKeys(false),
        SettingChange::CopyOnSelect(true),
        SettingChange::RightClick(RightClick::Paste),
        SettingChange::CtrlCCopies(false),
        SettingChange::WarnBeforePasting(false),
        SettingChange::CommandAlerts(false),
        SettingChange::CommandAlertsFrom(60),
        SettingChange::Sound(AlertSound::NeedsYou),
        SettingChange::PromptLines(PromptLines::One),
        SettingChange::PromptSymbol(PromptSymbol::try_from("λ".to_owned()).unwrap()),
        SettingChange::PromptEmptyLine(true),
        SettingChange::PromptFolder(FolderStyle::Name),
        SettingChange::PromptTimeFrom(60),
        part_shown(PromptPart::Exit, false),
    ]
}

fn part_shown(part: PromptPart, is_shown: bool) -> SettingChange {
    SettingChange::PromptPartShown(PromptPartShown { part, is_shown })
}

fn part_colour(part: PromptPart, colour: Option<PromptColour>) -> SettingChange {
    SettingChange::PromptPartColour(PromptPartColour { part, colour })
}

fn changes_of_shortcuts_and_colours() -> Vec<SettingChange> {
    vec![
        shortcut(
            ShortcutAction::SplitRight,
            ShortcutKeys::Changed(command_and('+')),
        ),
        shortcut(ShortcutAction::Zoom, ShortcutKeys::Default),
        shortcut(ShortcutAction::Find, ShortcutKeys::Removed),
        colour(ColourRole::Accent, Some(Colour::from_hex(0x123456))),
        colour(ColourRole::Black, Some(Colour::from_hex(0x00000a))),
        colour(ColourRole::FishColorCommand, None),
        part_colour(PromptPart::Folder, Some(PromptColour::Cyan)),
        part_colour(PromptPart::Clock, Some(PromptColour::Red)),
        part_colour(PromptPart::Folder, None),
    ]
}

fn sample_settings() -> Settings {
    read(COMMENTED_AND_REORDERED).settings
}

fn names_in(settings: &Settings) -> BTreeSet<String> {
    entries_of(settings)
        .into_iter()
        .map(|entry| entry.place.name)
        .collect()
}

fn names_changed_by(changes: Vec<SettingChange>) -> BTreeSet<String> {
    let before = Settings::default();
    let after = Settings::clone(&sample_settings());
    let after = changes.into_iter().fold(after, Settings::with_change);
    let values_before: Vec<String> = entries_of(&before)
        .iter()
        .map(|entry| format!("{:?} {}", entry.place, entry.value))
        .collect();
    entries_of(&after)
        .into_iter()
        .filter(|entry| !values_before.contains(&format!("{:?} {}", entry.place, entry.value)))
        .map(|entry| entry.place.name)
        .collect()
}

fn lines_also_in<'text>(text: &'text str, other_text: &str) -> Vec<&'text str> {
    let other_lines: BTreeSet<&str> = other_text.lines().collect();
    text.lines()
        .filter(|line| !line.is_empty() && other_lines.contains(line))
        .collect()
}

fn filled_line_count(text: &str) -> usize {
    text.lines().filter(|line| !line.is_empty()).count()
}

fn check_change(change: SettingChange, original_text: &str) {
    let home = Home::with_settings(original_text);
    let expected = read(original_text).settings.with_change(change.clone());

    let text = home.text_after_request(SettingsRequest::Change(change.clone()));

    assert_eq!(read(&text).settings, expected, "{change:?}\n{text}");
    let kept_lines = lines_also_in(original_text, &text);
    let changed_line_count = filled_line_count(original_text) - kept_lines.len();
    assert!(changed_line_count <= 1, "{change:?}\n{text}");
    assert_eq!(lines_also_in(&text, original_text), kept_lines);
    for comment in original_text.lines().filter_map(comment_in) {
        assert!(text.contains(comment), "{comment:?} is gone\n{text}");
    }
}

fn comment_in(line: &str) -> Option<&str> {
    line.find("# ").map(|start| &line[start..])
}

#[test]
fn every_setting_can_be_changed_and_read_back_from_a_commented_file() {
    for change in a_change_of_every_plain_setting() {
        check_change(change, COMMENTED_AND_REORDERED);
    }
}

#[test]
fn shortcuts_and_colours_can_be_changed_and_read_back_from_a_commented_file() {
    for change in changes_of_shortcuts_and_colours() {
        check_change(change, COMMENTED_AND_REORDERED);
    }
}

#[test]
fn the_checked_changes_leave_no_plain_setting_out() {
    let mut changes = a_change_of_every_plain_setting();
    let clock_first = PromptOrder::default().with_part_at(PromptPart::Clock, 0);
    changes.push(SettingChange::PromptParts(clock_first));
    let changed: BTreeSet<String> = names_changed_by(changes);
    let values_that_are_defaults_again: BTreeSet<String> =
        ["ask_before_stopping", "copy_on_select", "right_click"]
            .map(String::from)
            .into();

    let unchecked: BTreeSet<String> = names_in(&Settings::default())
        .difference(&changed)
        .cloned()
        .collect();
    assert_eq!(unchecked, values_that_are_defaults_again);
}

#[test]
fn a_new_order_keeps_the_layout_and_the_comments_of_the_list() {
    let home = Home::with_settings(COMMENTED_AND_REORDERED);
    let order = sample_settings()
        .prompt
        .parts
        .with_part_at(PromptPart::Clock, 0);

    let text = home.text_after_request(SettingsRequest::Change(SettingChange::PromptParts(
        order.clone(),
    )));

    assert_eq!(read(&text).settings.prompt.parts, order);
    let list = "parts = [\n  \"clock\", # where I am\n  \"folder\",\n  \"username\", \"branch\",\n  \"changes\", \"exit\",\n  \"time\", # last\n]\n";
    assert!(text.contains(list), "{text}");
}

#[test]
fn the_first_prompt_colour_opens_its_section() {
    let home = Home::with_settings("[prompt]\nempty_line = true\n\n[alerts]\nsound = \"all\"\n");

    let change = part_colour(PromptPart::Branch, Some(PromptColour::Blue));
    let text = home.text_after_request(SettingsRequest::Change(change.clone()));

    assert!(
        text.contains("[prompt.colors]\nbranch = \"blue\"\n"),
        "{text}"
    );
    let read_back = read(&text);
    assert_eq!(read_back.problems, []);
    assert_eq!(
        read_back.settings.prompt.role_of(PromptPart::Branch),
        ColourRole::Blue
    );
}

#[test]
fn a_part_gets_its_own_colour_back_when_that_colour_is_chosen() {
    let changed = Settings::default()
        .with_change(part_colour(PromptPart::Branch, Some(PromptColour::Red)))
        .with_change(part_colour(PromptPart::Branch, Some(PromptColour::Magenta)));

    assert_eq!(changed, Settings::default());
}

#[test]
fn a_change_touches_nothing_but_its_own_value() {
    let home = Home::with_settings(COMMENTED_AND_REORDERED);

    let text = home.text_after_request(SettingsRequest::Change(SettingChange::Cursor(
        CursorShape::Underline,
    )));

    let expected = COMMENTED_AND_REORDERED.replace("\"block\"", "\"underline\"");
    assert_eq!(text, expected);
}

#[test]
fn setting_a_colour_back_removes_only_its_line() {
    let home = Home::with_settings(COMMENTED_AND_REORDERED);

    let text = home.text_after_request(SettingsRequest::Change(colour(ColourRole::Accent, None)));

    let expected = COMMENTED_AND_REORDERED.replace("accent   =   \"#ddeeff\"\n", "");
    assert_eq!(text, expected);
}

#[test]
fn a_comment_behind_a_removed_entry_stays() {
    let home = Home::with_settings(COMMENTED_AND_REORDERED);
    let change = ShortcutChange {
        platform: Platform::Windows,
        action: ShortcutAction::Zoom,
        keys: ShortcutKeys::Default,
    };

    let text = home.text_after_request(SettingsRequest::Change(SettingChange::Shortcut(change)));

    let expected = COMMENTED_AND_REORDERED.replace(
        "zoom = \"Alt+Shift+M\" # M for maximise",
        "# M for maximise",
    );
    assert_eq!(text, expected);
}

#[test]
fn a_file_from_a_windows_editor_keeps_its_line_ends_and_its_mark() {
    let windows_text = format!("\u{feff}{}", COMMENTED_AND_REORDERED.replace('\n', "\r\n"));
    let home = Home::with_settings(&windows_text);

    let text = home.text_after_request(SettingsRequest::Change(SettingChange::Theme(
        ThemeName::Nord,
    )));

    assert_eq!(text, windows_text.replace("'Mocha'", "\"Nord\""));
}

#[test]
fn entries_in_braces_can_be_changed_and_removed() {
    let original = "colors = { accent = \"#112233\", black = \"#000001\" }\n";

    check_change(
        colour(ColourRole::Black, Some(Colour::from_hex(0x000002))),
        original,
    );
    check_change(colour(ColourRole::Accent, None), original);
}

#[test]
fn a_new_section_goes_to_the_end_of_the_file() {
    let home = Home::with_settings("# Mine\ntheme = \"Nord\"\n\n[mouse]\ncopy_on_select = false\n");

    let text = home.text_after_request(SettingsRequest::Change(SettingChange::Sound(
        AlertSound::All,
    )));

    assert_eq!(
        text,
        "# Mine\ntheme = \"Nord\"\n\n[mouse]\ncopy_on_select = false\n\n[alerts]\nsound = \"all\"\n"
    );
}

#[test]
fn a_broken_line_is_still_there_after_a_change() {
    let original = "theme = Nord\nblur = true\nblur = false\nwhat is this\n\n[mouse\n";
    let home = Home::with_settings(original);

    let text = home.text_after_request(SettingsRequest::Change(SettingChange::Ligatures(false)));

    for line in original.lines() {
        assert!(text.lines().any(|kept| kept == line), "{line:?}\n{text}");
    }
    assert!(!read(&text).settings.look.ligatures);
}

#[test]
fn choosing_a_theme_card_gives_the_plain_theme() {
    let home = Home::with_settings(COMMENTED_AND_REORDERED);

    let text = home.text_after_request(SettingsRequest::ChooseTheme(ThemeName::Gruvbox));

    let settings = read(&text).settings;
    assert_eq!(settings.look.theme, ThemeName::Gruvbox);
    assert!(settings.colors.is_empty());
    assert!(text.contains("# Softer than the theme's own colours"));
}

#[test]
fn restoring_shortcuts_leaves_the_other_system_alone() {
    let home = Home::with_settings(COMMENTED_AND_REORDERED);

    let text = home.text_after_request(SettingsRequest::RestoreShortcuts(Platform::Windows));

    let shortcuts = read(&text).settings.shortcuts;
    assert!(shortcuts[Platform::Windows].is_empty());
    assert_eq!(shortcuts[Platform::Mac].len(), 1);
}

#[test]
fn restoring_shortcuts_gives_function_keys_back_to_full_screen_programs() {
    let home = Home::with_settings("[terminal]\nfull_screen_function_keys = false\n");

    let text = home.text_after_request(SettingsRequest::RestoreShortcuts(Platform::Mac));

    assert_eq!(read(&text).settings, Settings::default());
}

#[test]
fn values_from_the_panel_stay_within_the_limits() {
    let settings = Settings::default()
        .with_change(SettingChange::FontSize(100.0))
        .with_change(SettingChange::LineHeight(0.1))
        .with_change(SettingChange::Opacity(3))
        .with_change(SettingChange::PanePadding(200))
        .with_change(SettingChange::FontFamily("  ".into()));

    let read_back = read(
        &Home::with_settings("")
            .text_after_request(SettingsRequest::Change(SettingChange::FontSize(100.0))),
    );
    assert!(read_back.problems.is_empty());
    assert_eq!(settings.look.opacity, 40);
    assert_eq!(settings.look.pane_padding, 32);
    assert_eq!(settings.look.font_family, "JetBrains Mono");
    assert_eq!(settings.look.font_size.to_string(), "24");
    assert_eq!(settings.look.line_height.to_string(), "1");
}
