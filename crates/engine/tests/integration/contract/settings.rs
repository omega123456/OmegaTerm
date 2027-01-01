use std::time::Duration;

use omegaterm_engine::contract::activity::{ExitStatus, FinishedCommand};
use omegaterm_engine::contract::background_agents::AgentPlace;
use omegaterm_engine::contract::settings::{
    AlertSettings, AlertSound, CursorShape, GeneralSettings, LookSettings, MouseSettings,
    NewAgents, NumberLimits, OptionKey, RightClick, Settings, TabRows, TerminalSettings, ThemeName,
    UpdateChecks,
};
use omegaterm_engine::contract::shells::{Platform, ShellId};
use serde::Serialize;

const DEFAULT_LOOK: &str = r#"theme = "Tokyo Night"
follow_system = false
font_family = "JetBrains Mono"
font_size = 13.0
line_height = 1.5
ligatures = true
blur = true
cursor = "bar"
opacity = 100
pane_padding = 12
tab_rows = "two_lines"
app_zoom = 100
"#;

const DEFAULT_GENERAL: &str = r#"shell_mac = "zsh"
shell_windows = "powershell"
shell_prompt = false
ssh_command_line = true
sudo_command_line = true
ask_before_stopping = true
update_checks = "daily"
worktree_folder = "~/.worktrees/$project"
resume_agents = true
new_agents = "ask"
"#;

const DEFAULT_TERMINAL: &str = r#"scrollback_lines = 10000
option_key = "auto"
daily_agent_rules = true
full_screen_function_keys = true
"#;

const DEFAULT_MOUSE: &str = r#"copy_on_select = true
right_click = "paste"
ctrl_c_copies = true
warn_before_pasting = true
"#;

const DEFAULT_ALERTS: &str = r#"commands = true
commands_from_seconds = 30
sound = "off"
"#;

fn as_toml(section: &impl Serialize) -> String {
    toml_edit::ser::to_string(section).unwrap()
}

#[test]
fn every_default_has_the_name_and_value_of_the_settings_table() {
    let settings = Settings::default();

    assert_eq!(as_toml(&settings.look), DEFAULT_LOOK);
    assert_eq!(as_toml(&settings.general), DEFAULT_GENERAL);
    assert_eq!(as_toml(&settings.terminal), DEFAULT_TERMINAL);
    assert_eq!(as_toml(&settings.mouse), DEFAULT_MOUSE);
    assert_eq!(as_toml(&settings.alerts), DEFAULT_ALERTS);
    assert!(
        settings
            .shortcuts
            .values()
            .all(|changes| changes.is_empty())
    );
    assert!(settings.colors.is_empty());
}

fn command_that_took(duration: Duration) -> FinishedCommand {
    FinishedCommand {
        text: None,
        exit_status: ExitStatus::SUCCESS,
        is_exit_status_known: true,
        duration,
    }
}

#[test]
fn only_commands_that_reach_the_time_limit_are_told_about() {
    let limit = Duration::from_secs(30);
    let just_too_short = command_that_took(limit - Duration::from_millis(1));
    let long_enough = command_that_took(limit);
    let alerts = AlertSettings::default();
    let switched_off = AlertSettings {
        commands: false,
        ..AlertSettings::default()
    };

    assert!(!alerts.tells_about(&just_too_short));
    assert!(alerts.tells_about(&long_enough));
    assert!(!switched_off.tells_about(&long_enough));
}

#[test]
fn a_missing_setting_gets_its_default() {
    let general: GeneralSettings = toml_edit::de::from_str("shell_mac = \"fish\"").unwrap();

    assert_eq!(
        general,
        GeneralSettings {
            shell_mac: ShellId::Fish,
            ..GeneralSettings::default()
        }
    );
    assert_eq!(
        toml_edit::de::from_str::<LookSettings>("").unwrap(),
        LookSettings::default()
    );
    assert_eq!(
        toml_edit::de::from_str::<TerminalSettings>("").unwrap(),
        TerminalSettings::default()
    );
    assert_eq!(
        toml_edit::de::from_str::<MouseSettings>("").unwrap(),
        MouseSettings::default()
    );
    assert_eq!(
        toml_edit::de::from_str::<AlertSettings>("").unwrap(),
        AlertSettings::default()
    );
}

#[test]
fn each_choice_has_the_values_of_the_settings_table() {
    let names = |choices: Vec<&str>| choices.join(" ");

    assert_eq!(
        ThemeName::ALL
            .iter()
            .map(|theme| theme.name())
            .collect::<Vec<_>>(),
        [
            "Tokyo Night",
            "Mocha",
            "Gruvbox",
            "Nord",
            "Graphite",
            "Paper",
            "High contrast"
        ]
    );
    assert_eq!(
        names(CursorShape::ALL.iter().map(|shape| shape.name()).collect()),
        "bar block underline hollow"
    );
    assert_eq!(
        names(TabRows::ALL.iter().map(|rows| rows.name()).collect()),
        "two_lines one_line"
    );
    assert_eq!(
        names(
            UpdateChecks::ALL
                .iter()
                .map(|checks| checks.name())
                .collect()
        ),
        "off hourly five_hours daily weekly"
    );
    assert_eq!(
        names(NewAgents::ALL.iter().map(|choice| choice.name()).collect()),
        "ask bottom right top left below_starter right_of_starter above_starter left_of_starter new_tab background"
    );
    assert_eq!(
        names(OptionKey::ALL.iter().map(|key| key.name()).collect()),
        "auto alt characters"
    );
    assert_eq!(
        names(RightClick::ALL.iter().map(|click| click.name()).collect()),
        "paste menu"
    );
    assert_eq!(
        names(AlertSound::ALL.iter().map(|sound| sound.name()).collect()),
        "off needs_you all"
    );
}

#[test]
fn numbers_stay_within_the_sliders() {
    assert!(NumberLimits::FONT_SIZE.allows(9.0));
    assert!(NumberLimits::FONT_SIZE.allows(24.0));
    assert!(!NumberLimits::FONT_SIZE.allows(24.5));
    assert!(!NumberLimits::LINE_HEIGHT.allows(0.95));
    assert!(!NumberLimits::OPACITY.allows(39.0));
    assert!(NumberLimits::PANE_PADDING.allows(0.0));
}

#[test]
fn each_system_has_its_own_default_shell() {
    let general = GeneralSettings::default();

    assert_eq!(general.default_shell(Platform::Mac), &ShellId::Zsh);
    assert_eq!(
        general.default_shell(Platform::Windows),
        &ShellId::PowerShell
    );
}

#[test]
fn every_place_for_agents_can_be_the_usual_one() {
    for place in AgentPlace::ALL {
        assert_eq!(NewAgents::always_at(*place).usual_place(), Some(*place));
    }
    assert_eq!(NewAgents::Ask.usual_place(), None);
    assert_eq!(NewAgents::StayInBackground.usual_place(), None);
}
