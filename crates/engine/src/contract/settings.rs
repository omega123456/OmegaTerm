use std::ops::RangeInclusive;
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::activity::FinishedCommand;
use super::background_agents::AgentPlace;
use super::colour_roles::ColourRole;
use super::colours::{Colour, ColourChanges};
use super::layout::OwnColours;
use super::prompt::{
    FolderStyle, PromptLines, PromptOrder, PromptPartColour, PromptPartShown, PromptSettings,
    PromptSymbol,
};
use super::shells::{Platform, ShellId};
use super::shortcuts::{KeyCombination, ShortcutAction, ShortcutChanges};
use super::worktrees::WorktreeFolder;

const DEFAULT_FONT_FAMILY: &str = "JetBrains Mono";
const DEFAULT_FONT_SIZE: f64 = 13.0;
const DEFAULT_LINE_HEIGHT: f64 = 1.5;
const DEFAULT_OPACITY: u8 = 100;
const DEFAULT_PANE_PADDING: u8 = 12;
const DEFAULT_APP_ZOOM: u16 = 100;
const DEFAULT_SCROLLBACK_LINES: usize = 10_000;
const DEFAULT_COMMANDS_FROM_SECONDS: u16 = 30;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NumberLimits {
    pub minimum: f64,
    pub maximum: f64,
    pub step: f64,
}

impl NumberLimits {
    pub const FONT_SIZE: Self = Self {
        minimum: 9.0,
        maximum: 24.0,
        step: 0.5,
    };
    pub const LINE_HEIGHT: Self = Self {
        minimum: 1.0,
        maximum: 2.0,
        step: 0.05,
    };
    pub const PANE_PADDING: Self = Self {
        minimum: 0.0,
        maximum: 32.0,
        step: 1.0,
    };
    pub const OPACITY: Self = Self {
        minimum: 40.0,
        maximum: 100.0,
        step: 1.0,
    };
    pub const COMMAND_ALERTS_FROM_SECONDS: Self = Self {
        minimum: 1.0,
        maximum: 3600.0,
        step: 1.0,
    };
    pub const PROMPT_TIME_FROM_SECONDS: Self = Self {
        minimum: 0.0,
        maximum: 3600.0,
        step: 1.0,
    };

    pub fn allows(self, value: f64) -> bool {
        (self.minimum..=self.maximum).contains(&value)
    }
}

named_choices! {
    #[derive(Default)]
    pub enum ThemeName {
        #[default]
        TokyoNight => "Tokyo Night",
        Mocha => "Mocha",
        Gruvbox => "Gruvbox",
        Nord => "Nord",
        Graphite => "Graphite",
        Paper => "Paper",
        HighContrast => "High contrast",
    }
}

impl ThemeName {
    pub const LIGHT_SYSTEM: Self = Self::Paper;
    pub const DARK_SYSTEM: Self = Self::TokyoNight;
}

named_choices! {
    #[derive(Default)]
    pub enum CursorShape {
        #[default]
        Bar => "bar",
        Block => "block",
        Underline => "underline",
        Hollow => "hollow",
    }
}

named_choices! {
    #[derive(Default)]
    pub enum TabRows {
        #[default]
        TwoLines => "two_lines",
        OneLine => "one_line",
    }
}

named_choices! {
    #[derive(Default)]
    pub enum UpdateChecks {
        Off => "off",
        Hourly => "hourly",
        FiveHours => "five_hours",
        #[default]
        Daily => "daily",
        Weekly => "weekly",
    }
}

named_choices! {
    #[derive(Default)]
    pub enum NewAgents {
        #[default]
        Ask => "ask",
        BottomOfTab => "bottom",
        RightOfTab => "right",
        TopOfTab => "top",
        LeftOfTab => "left",
        BelowStarter => "below_starter",
        RightOfStarter => "right_of_starter",
        AboveStarter => "above_starter",
        LeftOfStarter => "left_of_starter",
        NewTab => "new_tab",
        StayInBackground => "background",
    }
}

impl NewAgents {
    pub fn always_at(place: AgentPlace) -> Self {
        Self::from_name(place.name()).unwrap_or_default()
    }

    pub fn usual_place(self) -> Option<AgentPlace> {
        AgentPlace::from_name(self.name())
    }
}

named_choices! {
    #[derive(Default)]
    pub enum OptionKey {
        #[default]
        Automatic => "auto",
        Alt => "alt",
        Characters => "characters",
    }
}

named_choices! {
    #[derive(Default)]
    pub enum RightClick {
        #[default]
        Paste => "paste",
        Menu => "menu",
    }
}

named_choices! {
    #[derive(Default)]
    pub enum AlertSound {
        #[default]
        Off => "off",
        NeedsYou => "needs_you",
        All => "all",
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct LookSettings {
    pub theme: ThemeName,
    pub follow_system: bool,
    pub font_family: String,
    pub font_size: f64,
    pub line_height: f64,
    pub ligatures: bool,
    pub blur: bool,
    pub cursor: CursorShape,
    pub opacity: u8,
    pub pane_padding: u8,
    pub tab_rows: TabRows,
    pub app_zoom: u16,
}

impl LookSettings {
    pub const APP_ZOOM_STEPS: [u16; 19] = [
        50, 60, 70, 75, 80, 85, 90, 95, 100, 105, 110, 115, 120, 125, 130, 140, 150, 175, 200,
    ];
}

impl Default for LookSettings {
    fn default() -> Self {
        Self {
            theme: ThemeName::default(),
            follow_system: false,
            font_family: DEFAULT_FONT_FAMILY.into(),
            font_size: DEFAULT_FONT_SIZE,
            line_height: DEFAULT_LINE_HEIGHT,
            ligatures: true,
            blur: true,
            cursor: CursorShape::default(),
            opacity: DEFAULT_OPACITY,
            pane_padding: DEFAULT_PANE_PADDING,
            tab_rows: TabRows::default(),
            app_zoom: DEFAULT_APP_ZOOM,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct GeneralSettings {
    pub shell_mac: ShellId,
    pub shell_windows: ShellId,
    pub shell_prompt: bool,
    pub ssh_command_line: bool,
    pub sudo_command_line: bool,
    pub ask_before_stopping: bool,
    pub update_checks: UpdateChecks,
    pub worktree_folder: WorktreeFolder,
    pub resume_agents: bool,
    pub new_agents: NewAgents,
}

impl GeneralSettings {
    pub const fn default_shell(&self, platform: Platform) -> &ShellId {
        match platform {
            Platform::Mac => &self.shell_mac,
            Platform::Windows => &self.shell_windows,
        }
    }
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            shell_mac: ShellId::system_default(Platform::Mac),
            shell_windows: ShellId::system_default(Platform::Windows),
            shell_prompt: false,
            ssh_command_line: true,
            sudo_command_line: true,
            ask_before_stopping: true,
            update_checks: UpdateChecks::default(),
            worktree_folder: WorktreeFolder::default(),
            resume_agents: true,
            new_agents: NewAgents::default(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct TerminalSettings {
    pub scrollback_lines: usize,
    pub option_key: OptionKey,
    pub daily_agent_rules: bool,
    pub full_screen_function_keys: bool,
}

impl TerminalSettings {
    pub const OFFERED_SCROLLBACK_LINES: RangeInclusive<usize> = 1_000..=100_000;
}

impl Default for TerminalSettings {
    fn default() -> Self {
        Self {
            scrollback_lines: DEFAULT_SCROLLBACK_LINES,
            option_key: OptionKey::default(),
            daily_agent_rules: true,
            full_screen_function_keys: true,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct MouseSettings {
    pub copy_on_select: bool,
    pub right_click: RightClick,
    pub ctrl_c_copies: bool,
    pub warn_before_pasting: bool,
}

impl Default for MouseSettings {
    fn default() -> Self {
        Self {
            copy_on_select: true,
            right_click: RightClick::default(),
            ctrl_c_copies: true,
            warn_before_pasting: true,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct AlertSettings {
    pub commands: bool,
    pub commands_from_seconds: u16,
    pub sound: AlertSound,
}

impl AlertSettings {
    pub fn tells_about(&self, finished: &FinishedCommand) -> bool {
        let shortest_told = Duration::from_secs(self.commands_from_seconds.into());
        self.commands && finished.duration >= shortest_told
    }
}

impl Default for AlertSettings {
    fn default() -> Self {
        Self {
            commands: true,
            commands_from_seconds: DEFAULT_COMMANDS_FROM_SECONDS,
            sound: AlertSound::default(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings {
    pub look: LookSettings,
    pub general: GeneralSettings,
    pub terminal: TerminalSettings,
    pub mouse: MouseSettings,
    pub alerts: AlertSettings,
    pub prompt: PromptSettings,
    pub shortcuts: ShortcutChanges,
    pub colors: ColourChanges,
}

named_choices! {
    pub enum SettingName {
        Theme => "theme",
        FollowSystem => "follow_system",
        FontFamily => "font_family",
        FontSize => "font_size",
        LineHeight => "line_height",
        Ligatures => "ligatures",
        Blur => "blur",
        Cursor => "cursor",
        Opacity => "opacity",
        PanePadding => "pane_padding",
        TabRows => "tab_rows",
        AppZoom => "app_zoom",
        DefaultShell => "shell",
        ShellPrompt => "shell_prompt",
        SshCommandLine => "ssh_command_line",
        SudoCommandLine => "sudo_command_line",
        AskBeforeStopping => "ask_before_stopping",
        UpdateChecks => "update_checks",
        WorktreeFolder => "worktree_folder",
        ResumeAgents => "resume_agents",
        NewAgents => "new_agents",
        ScrollbackLines => "scrollback_lines",
        OptionKey => "option_key",
        DailyAgentRules => "daily_agent_rules",
        FullScreenFunctionKeys => "full_screen_function_keys",
        CopyOnSelect => "copy_on_select",
        RightClick => "right_click",
        CtrlCCopies => "ctrl_c_copies",
        WarnBeforePasting => "warn_before_pasting",
        CommandAlerts => "commands",
        CommandAlertsFrom => "commands_from_seconds",
        Sound => "sound",
        PromptParts => "parts",
        PromptLines => "lines",
        PromptSymbol => "symbol",
        PromptEmptyLine => "empty_line",
        PromptFolder => "folder",
        PromptTimeFrom => "time_from_seconds",
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum SettingChange {
    Theme(ThemeName),
    FollowSystem(bool),
    FontFamily(String),
    FontSize(f64),
    LineHeight(f64),
    Ligatures(bool),
    Blur(bool),
    Cursor(CursorShape),
    Opacity(u8),
    PanePadding(u8),
    TabRows(TabRows),
    AppZoom(u16),
    DefaultShell(ShellId),
    ShellPrompt(bool),
    SshCommandLine(bool),
    SudoCommandLine(bool),
    AskBeforeStopping(bool),
    UpdateChecks(UpdateChecks),
    WorktreeFolder(WorktreeFolder),
    ResumeAgents(bool),
    NewAgents(NewAgents),
    ScrollbackLines(usize),
    OptionKey(OptionKey),
    DailyAgentRules(bool),
    FullScreenFunctionKeys(bool),
    CopyOnSelect(bool),
    RightClick(RightClick),
    CtrlCCopies(bool),
    WarnBeforePasting(bool),
    CommandAlerts(bool),
    CommandAlertsFrom(u16),
    Sound(AlertSound),
    PromptParts(PromptOrder),
    PromptLines(PromptLines),
    PromptSymbol(PromptSymbol),
    PromptEmptyLine(bool),
    PromptFolder(FolderStyle),
    PromptTimeFrom(u16),
    PromptPartShown(PromptPartShown),
    PromptPartColour(PromptPartColour),
    Shortcut(ShortcutChange),
    Colour(ColourChange),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShortcutKeys {
    Default,
    Removed,
    Changed(KeyCombination),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShortcutChange {
    pub platform: Platform,
    pub action: ShortcutAction,
    pub keys: ShortcutKeys,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ColourChange {
    pub role: ColourRole,
    pub colour: Option<Colour>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SettingsRequest {
    Change(SettingChange),
    ChangeInOneStep(Vec<SettingChange>),
    ChooseTheme(ThemeName),
    RestoreShortcuts(Platform),
    RememberOwnColours(OwnColours),
    RememberOwnColoursInOneStep(OwnColours),
    Undo,
}

#[derive(Clone, Debug, PartialEq)]
pub enum UndoStep {
    Settings(Arc<Settings>),
    OwnColours(OwnColours),
}
