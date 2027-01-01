use omegaterm_engine::contract::prompt::{
    FolderStyle, PromptColour, PromptLines, PromptOrder, PromptPart, PromptSymbol,
};
use omegaterm_engine::contract::settings::{
    AlertSound, ColourChange, CursorShape, NewAgents, OptionKey, RightClick, SettingChange,
    SettingName, ShortcutChange, ShortcutKeys, TabRows, UpdateChecks,
};
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

const DIGITS_IN_A_GROUP: usize = 3;
const GROUP_SEPARATOR: &str = ",";
pub(super) const NO_KEYS: &str = "None";

pub(super) const fn name_of(setting: SettingName) -> &'static str {
    match setting {
        SettingName::Theme => "theme",
        SettingName::FollowSystem => "following the system",
        SettingName::FontFamily => "font",
        SettingName::FontSize => "font size",
        SettingName::LineHeight => "line height",
        SettingName::Ligatures => "ligatures",
        SettingName::Blur => "blur",
        SettingName::Cursor => "cursor",
        SettingName::Opacity => "background opacity",
        SettingName::PanePadding => "space around text",
        SettingName::TabRows => "tab rows",
        SettingName::AppZoom => "zoom",
        SettingName::DefaultShell => "shell",
        SettingName::ShellPrompt => "the shell's own prompt",
        SettingName::SshCommandLine => "the command line over SSH",
        SettingName::SudoCommandLine => "the command line after sudo and su",
        SettingName::AskBeforeStopping => "asking before stopping",
        SettingName::UpdateChecks => "checking for updates",
        SettingName::WorktreeFolder => "the worktree folder",
        SettingName::ResumeAgents => "resuming agents",
        SettingName::NewAgents => "opening background agents",
        SettingName::ScrollbackLines => "saved lines",
        SettingName::OptionKey => "Option key",
        SettingName::DailyAgentRules => "daily agent rules",
        SettingName::FullScreenFunctionKeys => "function keys for full-screen programs",
        SettingName::CopyOnSelect => "copying selected text",
        SettingName::RightClick => "right-click",
        SettingName::CtrlCCopies => "copying with Ctrl+C",
        SettingName::WarnBeforePasting => "warning before pasting",
        SettingName::CommandAlerts => "command alerts",
        SettingName::CommandAlertsFrom => "the time limit for command alerts",
        SettingName::Sound => "sound",
        SettingName::PromptParts => "the order of the parts",
        SettingName::PromptLines => "the layout",
        SettingName::PromptSymbol => "the symbol",
        SettingName::PromptEmptyLine => "the empty line",
        SettingName::PromptFolder => "the folder",
        SettingName::PromptTimeFrom => "the time limit",
    }
}

pub(super) fn value_text(change: &SettingChange) -> String {
    match change {
        SettingChange::FollowSystem(is_on)
        | SettingChange::Ligatures(is_on)
        | SettingChange::Blur(is_on)
        | SettingChange::ShellPrompt(is_on)
        | SettingChange::SshCommandLine(is_on)
        | SettingChange::SudoCommandLine(is_on)
        | SettingChange::ResumeAgents(is_on)
        | SettingChange::AskBeforeStopping(is_on)
        | SettingChange::DailyAgentRules(is_on)
        | SettingChange::FullScreenFunctionKeys(is_on)
        | SettingChange::CopyOnSelect(is_on)
        | SettingChange::CtrlCCopies(is_on)
        | SettingChange::WarnBeforePasting(is_on)
        | SettingChange::CommandAlerts(is_on)
        | SettingChange::PromptEmptyLine(is_on) => on_or_off(*is_on).into(),
        SettingChange::FontSize(number) | SettingChange::LineHeight(number) => number.to_string(),
        SettingChange::PanePadding(padding) => padding.to_string(),
        SettingChange::Opacity(percent) => format!("{percent}%"),
        SettingChange::AppZoom(percent) => format!("{percent}%"),
        SettingChange::ScrollbackLines(lines) => with_separators(*lines),
        SettingChange::Theme(theme) => theme.to_string(),
        SettingChange::FontFamily(family) => family.clone(),
        SettingChange::Cursor(shape) => cursor_text(*shape).into(),
        SettingChange::TabRows(rows) => tab_rows_text(*rows).into(),
        SettingChange::DefaultShell(shell) => shell.label(),
        SettingChange::WorktreeFolder(folder) => folder.to_string(),
        SettingChange::UpdateChecks(checks) => update_checks_text(*checks).into(),
        SettingChange::NewAgents(choice) => new_agents_text(*choice).into(),
        SettingChange::OptionKey(option_key) => option_key_text(*option_key).into(),
        SettingChange::RightClick(action) => right_click_text(*action).into(),
        SettingChange::Sound(sound) => sound_text(*sound).into(),
        SettingChange::PromptParts(order) => order_text(order).into(),
        SettingChange::PromptLines(lines) => prompt_lines_text(*lines).into(),
        SettingChange::PromptSymbol(symbol) => symbol_text(symbol),
        SettingChange::PromptFolder(style) => folder_style_text(*style).into(),
        SettingChange::PromptTimeFrom(seconds) | SettingChange::CommandAlertsFrom(seconds) => {
            seconds_text(*seconds)
        }
        SettingChange::PromptPartShown(change) => on_or_off(change.is_shown).into(),
        SettingChange::PromptPartColour(change) => change
            .colour
            .map_or("its own colour", prompt_colour_text)
            .into(),
        SettingChange::Shortcut(change) => shortcut_text(*change),
        SettingChange::Colour(change) => colour_text(*change),
    }
}

const fn on_or_off(is_on: bool) -> &'static str {
    match is_on {
        true => "on",
        false => "off",
    }
}

pub(super) const fn cursor_text(shape: CursorShape) -> &'static str {
    match shape {
        CursorShape::Bar => "Bar",
        CursorShape::Block => "Block",
        CursorShape::Underline => "Underline",
        CursorShape::Hollow => "Hollow",
    }
}

pub(super) const fn tab_rows_text(rows: TabRows) -> &'static str {
    match rows {
        TabRows::TwoLines => "Two lines",
        TabRows::OneLine => "One line",
    }
}

pub(super) const fn update_checks_text(checks: UpdateChecks) -> &'static str {
    match checks {
        UpdateChecks::Off => "Off",
        UpdateChecks::Hourly => "Every hour",
        UpdateChecks::FiveHours => "Every 5 hours",
        UpdateChecks::Daily => "Every day",
        UpdateChecks::Weekly => "Every week",
    }
}

pub(super) const fn new_agents_text(choice: NewAgents) -> &'static str {
    match choice {
        NewAgents::Ask => "Ask where to open them",
        NewAgents::BottomOfTab => "At the bottom of the tab",
        NewAgents::RightOfTab => "At the right of the tab",
        NewAgents::TopOfTab => "At the top of the tab",
        NewAgents::LeftOfTab => "At the left of the tab",
        NewAgents::BelowStarter => "Below the agent that started them",
        NewAgents::RightOfStarter => "Right of the agent that started them",
        NewAgents::AboveStarter => "Above the agent that started them",
        NewAgents::LeftOfStarter => "Left of the agent that started them",
        NewAgents::NewTab => "In a new tab",
        NewAgents::StayInBackground => "Leave them under the bell",
    }
}

pub(super) const fn right_click_text(action: RightClick) -> &'static str {
    match action {
        RightClick::Paste => "Pastes",
        RightClick::Menu => "Opens a menu",
    }
}

pub(super) const fn sound_text(sound: AlertSound) -> &'static str {
    match sound {
        AlertSound::Off => "Off",
        AlertSound::NeedsYou => "Needs you",
        AlertSound::All => "All alerts",
    }
}

const fn option_key_text(option_key: OptionKey) -> &'static str {
    match option_key {
        OptionKey::Automatic => "Automatic",
        OptionKey::Alt => "Alt",
        OptionKey::Characters => "Characters",
    }
}

fn order_text(order: &PromptOrder) -> &'static str {
    let is_usual = *order == PromptOrder::default();
    match is_usual {
        true => "the usual one",
        false => "changed",
    }
}

pub(super) const fn prompt_lines_text(lines: PromptLines) -> &'static str {
    match lines {
        PromptLines::Two => "Two lines",
        PromptLines::One => "One line",
    }
}

pub(super) const fn folder_style_text(style: FolderStyle) -> &'static str {
    match style {
        FolderStyle::WhenNeeded => "Shorten when there's no room",
        FolderStyle::Always => "Always shorten",
        FolderStyle::Name => "Only the folder's name",
    }
}

fn symbol_text(symbol: &PromptSymbol) -> String {
    let is_empty = symbol.as_str().is_empty();
    match is_empty {
        true => "none".into(),
        false => symbol.to_string(),
    }
}

fn seconds_text(seconds: u16) -> String {
    match seconds {
        1 => "1 second".into(),
        _ => format!("{seconds} seconds"),
    }
}

pub(super) const fn prompt_colour_text(colour: PromptColour) -> &'static str {
    match colour {
        PromptColour::Foreground => "text colour",
        PromptColour::QuietText => "quiet text",
        PromptColour::Red => "red",
        PromptColour::Yellow => "yellow",
        PromptColour::Green => "green",
        PromptColour::Cyan => "cyan",
        PromptColour::Blue => "blue",
        PromptColour::Magenta => "magenta",
    }
}

pub(super) const fn part_label(part: PromptPart) -> &'static str {
    match part {
        PromptPart::Username => "Username",
        PromptPart::Folder => "Folder",
        PromptPart::Branch => "Branch",
        PromptPart::Changes => "Git changes",
        PromptPart::Exit => "Failure",
        PromptPart::Time => "Command time",
        PromptPart::Clock => "Clock",
    }
}

pub(super) fn part_with_new_values(part: PromptPart, changes: &[SettingChange]) -> String {
    let values: Vec<String> = changes.iter().map(value_text).collect();
    format!("{} to {}", part_label(part), values.join(" and "))
}

pub(super) fn default_keys_text(action: ShortcutAction, platform: Platform) -> &'static str {
    match action.default_keys_text(platform) {
        "" => NO_KEYS,
        keys => keys,
    }
}

fn shortcut_text(change: ShortcutChange) -> String {
    match change.keys {
        ShortcutKeys::Default => default_keys_text(change.action, change.platform).into(),
        ShortcutKeys::Removed => NO_KEYS.into(),
        ShortcutKeys::Changed(keys) => keys.text(change.platform),
    }
}

fn colour_text(change: ColourChange) -> String {
    change
        .colour
        .map_or_else(|| "the theme's colour".into(), |colour| colour.to_string())
}

pub(super) fn with_separators(number: usize) -> String {
    let digits = number.to_string();
    let groups = digits.as_bytes().rchunks(DIGITS_IN_A_GROUP).rev();
    groups
        .map(String::from_utf8_lossy)
        .collect::<Vec<_>>()
        .join(GROUP_SEPARATOR)
}
