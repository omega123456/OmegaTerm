use crate::contract::colours::ColourChanges;
use crate::contract::prompt::{PromptColours, PromptPartColour, PromptPartShown, PromptSettings};
use crate::contract::settings::{
    AlertSettings, ColourChange, LookSettings, NumberLimits, SettingChange, Settings,
    ShortcutChange, ShortcutKeys, TerminalSettings, ThemeName,
};
use crate::contract::shells::{Platform, ShellId};

use super::accepted_values::nearest_step;
use super::shortcuts::with_shortcut;

const HUNDREDTHS: f64 = 100.0;

impl Settings {
    pub fn with_change(mut self, change: SettingChange) -> Self {
        match change {
            SettingChange::Theme(theme) => self.look.theme = theme,
            SettingChange::FollowSystem(follows) => self.look.follow_system = follows,
            SettingChange::FontFamily(family) => self = self.with_font_family(family),
            SettingChange::FontSize(size) => {
                self.look.font_size = limited(size, NumberLimits::FONT_SIZE);
            }
            SettingChange::LineHeight(height) => {
                self.look.line_height = limited(height, NumberLimits::LINE_HEIGHT);
            }
            SettingChange::Ligatures(are_on) => self.look.ligatures = are_on,
            SettingChange::Blur(is_on) => self.look.blur = is_on,
            SettingChange::Cursor(shape) => self.look.cursor = shape,
            SettingChange::Opacity(percent) => {
                self.look.opacity = nearest_allowed(percent, NumberLimits::OPACITY);
            }
            SettingChange::PanePadding(padding) => {
                self.look.pane_padding = nearest_allowed(padding, NumberLimits::PANE_PADDING);
            }
            SettingChange::TabRows(rows) => self.look.tab_rows = rows,
            SettingChange::AppZoom(percent) => {
                self.look.app_zoom = nearest_step(percent.into(), &LookSettings::APP_ZOOM_STEPS);
            }
            SettingChange::DefaultShell(shell) => self = self.with_default_shell(shell),
            SettingChange::ShellPrompt(is_shown) => self.general.shell_prompt = is_shown,
            SettingChange::SshCommandLine(is_on) => self.general.ssh_command_line = is_on,
            SettingChange::SudoCommandLine(is_on) => self.general.sudo_command_line = is_on,
            SettingChange::AskBeforeStopping(asks) => self.general.ask_before_stopping = asks,
            SettingChange::UpdateChecks(checks) => self.general.update_checks = checks,
            SettingChange::WorktreeFolder(folder) => self.general.worktree_folder = folder,
            SettingChange::ResumeAgents(resumes) => self.general.resume_agents = resumes,
            SettingChange::NewAgents(choice) => self.general.new_agents = choice,
            SettingChange::ScrollbackLines(lines) => self.terminal.scrollback_lines = lines,
            SettingChange::OptionKey(option_key) => self.terminal.option_key = option_key,
            SettingChange::DailyAgentRules(are_on) => self.terminal.daily_agent_rules = are_on,
            SettingChange::FullScreenFunctionKeys(are_on) => {
                self.terminal.full_screen_function_keys = are_on;
            }
            SettingChange::CopyOnSelect(copies) => self.mouse.copy_on_select = copies,
            SettingChange::RightClick(action) => self.mouse.right_click = action,
            SettingChange::CtrlCCopies(copies) => self.mouse.ctrl_c_copies = copies,
            SettingChange::WarnBeforePasting(warns) => self.mouse.warn_before_pasting = warns,
            SettingChange::CommandAlerts(_)
            | SettingChange::CommandAlertsFrom(_)
            | SettingChange::Sound(_) => self.alerts = self.alerts.with_change(&change),
            SettingChange::PromptParts(_)
            | SettingChange::PromptLines(_)
            | SettingChange::PromptSymbol(_)
            | SettingChange::PromptEmptyLine(_)
            | SettingChange::PromptFolder(_)
            | SettingChange::PromptTimeFrom(_)
            | SettingChange::PromptPartShown(_)
            | SettingChange::PromptPartColour(_) => self.prompt = self.prompt.with_change(change),
            SettingChange::Shortcut(change) => self = self.with_shortcut_change(change),
            SettingChange::Colour(change) => self.colors = with_colour(self.colors, change),
        }
        self
    }

    pub fn with_chosen_theme(mut self, theme: ThemeName) -> Self {
        self.look.theme = theme;
        self.look.follow_system = false;
        self.colors.clear();
        self
    }

    pub fn with_default_shortcuts(mut self, platform: Platform) -> Self {
        let default = TerminalSettings::default();
        self.terminal.full_screen_function_keys = default.full_screen_function_keys;
        self.shortcuts[platform].retain(|action, _| action.is_retired());
        self
    }

    fn with_font_family(mut self, family: String) -> Self {
        if !family.trim().is_empty() {
            self.look.font_family = family;
        }
        self
    }

    fn with_default_shell(mut self, shell: ShellId) -> Self {
        match shell.platform() {
            Platform::Mac => self.general.shell_mac = shell,
            Platform::Windows => self.general.shell_windows = shell,
        }
        self
    }

    fn with_shortcut_change(mut self, change: ShortcutChange) -> Self {
        if can_be_used(change.keys) {
            self.shortcuts = with_shortcut(self.shortcuts, change);
        }
        self
    }
}

impl AlertSettings {
    fn with_change(mut self, change: &SettingChange) -> Self {
        match change {
            SettingChange::CommandAlerts(are_on) => self.commands = *are_on,
            SettingChange::CommandAlertsFrom(seconds) => self = self.with_commands_from(*seconds),
            SettingChange::Sound(sound) => self.sound = *sound,
            _ => {}
        }
        self
    }

    fn with_commands_from(mut self, seconds: u16) -> Self {
        if NumberLimits::COMMAND_ALERTS_FROM_SECONDS.allows(seconds.into()) {
            self.commands_from_seconds = seconds;
        }
        self
    }
}

impl PromptSettings {
    fn with_change(mut self, change: SettingChange) -> Self {
        match change {
            SettingChange::PromptParts(order) => self.parts = order,
            SettingChange::PromptLines(lines) => self.lines = lines,
            SettingChange::PromptSymbol(symbol) => self.symbol = symbol,
            SettingChange::PromptEmptyLine(is_on) => self.empty_line = is_on,
            SettingChange::PromptFolder(style) => self.folder = style,
            SettingChange::PromptTimeFrom(seconds) => self = self.with_time_from(seconds),
            SettingChange::PromptPartShown(change) => self = self.with_part_shown(change),
            SettingChange::PromptPartColour(change) => {
                self.colors = with_part_colour(self.colors, change);
            }
            _ => {}
        }
        self
    }

    fn with_time_from(mut self, seconds: u16) -> Self {
        if NumberLimits::PROMPT_TIME_FROM_SECONDS.allows(seconds.into()) {
            self.time_from_seconds = seconds;
        }
        self
    }

    fn with_part_shown(mut self, change: PromptPartShown) -> Self {
        self.hidden.remove(&change.part);
        if !change.is_shown {
            self.hidden.insert(change.part);
        }
        self
    }
}

fn with_part_colour(mut colours: PromptColours, change: PromptPartColour) -> PromptColours {
    let PromptPartColour { part, colour } = change;
    let own_role = part.own_role();
    colours.remove(&part);
    let new_colour = colour.filter(|colour| colour.role() != own_role);
    colours.extend(new_colour.map(|colour| (part, colour)));
    colours
}

fn can_be_used(keys: ShortcutKeys) -> bool {
    match keys {
        ShortcutKeys::Default | ShortcutKeys::Removed => true,
        ShortcutKeys::Changed(keys) => keys.can_be_shortcut(),
    }
}

pub fn with_colour(mut colours: ColourChanges, change: ColourChange) -> ColourChanges {
    colours.remove(&change.role);
    colours.extend(change.colour.map(|colour| (change.role, colour)));
    colours
}

fn limited(value: f64, limits: NumberLimits) -> f64 {
    let rounded = (value * HUNDREDTHS).round() / HUNDREDTHS;
    rounded.max(limits.minimum).min(limits.maximum)
}

fn nearest_allowed(value: u8, limits: NumberLimits) -> u8 {
    (0..=u8::MAX)
        .filter(|candidate| limits.allows(f64::from(*candidate)))
        .min_by_key(|candidate| candidate.abs_diff(value))
        .unwrap_or(value)
}
