use std::collections::BTreeSet;

use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::{Colour, ColourChanges};
use omegaterm_engine::contract::prompt::{
    PromptColour, PromptPart, PromptPartColour, PromptPartShown,
};
use omegaterm_engine::contract::settings::{SettingChange, SettingName, Settings, SettingsRequest};
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::settings::entries::entries_of;

use super::support::{Home, read};

const EVERYTHING_CHANGED: &str = r#"theme = "Nord"
follow_system = true
font_family = "Menlo"
font_size = 20.0
line_height = 1.2
ligatures = false
blur = false
cursor = "block"
opacity = 80
pane_padding = 4
tab_rows = "one_line"
app_zoom = 150

[general]
shell_mac = "fish"
shell_windows = "pwsh"
shell_prompt = true
ssh_command_line = false
sudo_command_line = false
ask_before_stopping = false
update_checks = "off"
worktree_folder = "~/copies/$project"
resume_agents = false
new_agents = "new_tab"

[terminal]
scrollback_lines = 5000
option_key = "alt"
daily_agent_rules = false
full_screen_function_keys = false

[mouse]
copy_on_select = false
right_click = "menu"
ctrl_c_copies = false
warn_before_pasting = false

[alerts]
commands = false
commands_from_seconds = 60
sound = "all"

[prompt]
parts = ["clock", "username", "folder", "branch", "exit", "time"]
hidden = []
lines = "one"
symbol = "λ"
empty_line = true
folder = "always"
time_from_seconds = 10
"#;

const COMMENTED: &str = r##"# Mine
font_size = 16.5 # for the big screen
theme = "Nord"

[colors]
fish_color_quote = "#aabbcc" # softer
"##;

const CHANGED_PART_BY_PART: &str = "hidden";

fn changes_to_defaults(settings: &Settings, platform: Platform) -> Vec<SettingChange> {
    SettingName::ALL
        .iter()
        .filter_map(|name| settings.change_to_default(*name, platform))
        .collect()
}

fn changes_to_default_parts(settings: &Settings) -> Vec<SettingChange> {
    PromptPart::ALL
        .iter()
        .flat_map(|part| settings.changes_to_default_part(*part))
        .collect()
}

#[test]
fn a_part_of_the_prompt_goes_back_with_its_colour() {
    let part = PromptPart::Clock;
    let shown = SettingChange::PromptPartShown(PromptPartShown {
        part,
        is_shown: true,
    });
    let coloured = SettingChange::PromptPartColour(PromptPartColour {
        part,
        colour: Some(PromptColour::Red),
    });
    let settings = Settings::default().with_change(shown).with_change(coloured);

    let changes = settings.changes_to_default_part(part);

    assert_eq!(changes.len(), 2);
    assert_eq!(settings.changes_to_default_part(PromptPart::Folder), []);
    let after = changes.into_iter().fold(settings, Settings::with_change);
    assert_eq!(after, Settings::default());
}

#[test]
fn settings_at_their_default_need_no_change() {
    for platform in [Platform::Mac, Platform::Windows] {
        assert_eq!(changes_to_defaults(&Settings::default(), platform), []);
    }
    assert_eq!(changes_to_default_parts(&Settings::default()), []);
}

#[test]
fn every_setting_goes_back_to_its_default() {
    let read = read(EVERYTHING_CHANGED);
    assert_eq!(read.problems, []);

    let on_mac = changes_to_defaults(&read.settings, Platform::Mac);
    assert_eq!(on_mac.len(), SettingName::ALL.len());
    let on_both = on_mac
        .into_iter()
        .chain(changes_to_defaults(&read.settings, Platform::Windows))
        .chain(changes_to_default_parts(&read.settings));

    let reset = on_both.fold(read.settings, Settings::with_change);
    assert_eq!(reset, Settings::default());
}

#[test]
fn every_setting_in_the_file_has_a_name() {
    let mut names: BTreeSet<&str> = SettingName::ALL.iter().map(|name| name.name()).collect();
    names.insert(CHANGED_PART_BY_PART);

    for entry in entries_of(&Settings::default()) {
        let name = entry.place.name.replace("_mac", "").replace("_windows", "");
        assert!(names.contains(name.as_str()), "{name} is missing");
    }
}

#[test]
fn the_shell_of_the_other_system_stays() {
    let settings = read(EVERYTHING_CHANGED).settings;

    let change = settings
        .change_to_default(SettingName::DefaultShell, Platform::Mac)
        .unwrap();
    let after = settings.clone().with_change(change);

    assert_eq!(
        after.general.shell_mac,
        Settings::default().general.shell_mac
    );
    assert_eq!(after.general.shell_windows, settings.general.shell_windows);
}

#[test]
fn all_own_colours_can_go_back_to_the_theme() {
    let red = Colour::from_hex(0xff0000);
    let settings = Settings {
        colors: ColourChanges::from([(ColourRole::Red, red), (ColourRole::Accent, red)]),
        ..Settings::default()
    };

    let changes = settings.changes_to_theme_colours();

    assert_eq!(changes.len(), 2);
    let after = changes.into_iter().fold(settings, Settings::with_change);
    assert_eq!(after, Settings::default());
}

#[test]
fn a_reset_keeps_the_place_and_the_comments_in_the_file() {
    let home = Home::with_settings(COMMENTED);
    let settings = read(COMMENTED).settings;
    let font_size = settings
        .change_to_default(SettingName::FontSize, Platform::Mac)
        .unwrap();
    let mut changes = settings.changes_to_theme_colours();
    changes.push(font_size);

    let text = home.text_after_request(SettingsRequest::ChangeInOneStep(changes));

    assert_eq!(
        text,
        "# Mine\nfont_size = 13.0 # for the big screen\ntheme = \"Nord\"\n\n[colors]\n# softer\n"
    );
}
