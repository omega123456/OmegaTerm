use crate::contract::prompt::{PromptPart, PromptPartColour, PromptPartShown, PromptSettings};
use crate::contract::settings::{ColourChange, SettingChange, SettingName, Settings};
use crate::contract::shells::Platform;

impl Settings {
    pub fn change_to_value_of(&self, name: SettingName, platform: Platform) -> SettingChange {
        let general = &self.general;
        let prompt = &self.prompt;
        match name {
            SettingName::Theme => SettingChange::Theme(self.look.theme),
            SettingName::FollowSystem => SettingChange::FollowSystem(self.look.follow_system),
            SettingName::FontFamily => SettingChange::FontFamily(self.look.font_family.clone()),
            SettingName::FontSize => SettingChange::FontSize(self.look.font_size),
            SettingName::LineHeight => SettingChange::LineHeight(self.look.line_height),
            SettingName::Ligatures => SettingChange::Ligatures(self.look.ligatures),
            SettingName::Blur => SettingChange::Blur(self.look.blur),
            SettingName::Cursor => SettingChange::Cursor(self.look.cursor),
            SettingName::Opacity => SettingChange::Opacity(self.look.opacity),
            SettingName::PanePadding => SettingChange::PanePadding(self.look.pane_padding),
            SettingName::TabRows => SettingChange::TabRows(self.look.tab_rows),
            SettingName::AppZoom => SettingChange::AppZoom(self.look.app_zoom),
            SettingName::DefaultShell => {
                SettingChange::DefaultShell(general.default_shell(platform).clone())
            }
            SettingName::ShellPrompt => SettingChange::ShellPrompt(general.shell_prompt),
            SettingName::SshCommandLine => SettingChange::SshCommandLine(general.ssh_command_line),
            SettingName::SudoCommandLine => {
                SettingChange::SudoCommandLine(general.sudo_command_line)
            }
            SettingName::AskBeforeStopping => {
                SettingChange::AskBeforeStopping(general.ask_before_stopping)
            }
            SettingName::UpdateChecks => SettingChange::UpdateChecks(general.update_checks),
            SettingName::WorktreeFolder => {
                SettingChange::WorktreeFolder(general.worktree_folder.clone())
            }
            SettingName::ResumeAgents => SettingChange::ResumeAgents(general.resume_agents),
            SettingName::NewAgents => SettingChange::NewAgents(general.new_agents),
            SettingName::ScrollbackLines => {
                SettingChange::ScrollbackLines(self.terminal.scrollback_lines)
            }
            SettingName::OptionKey => SettingChange::OptionKey(self.terminal.option_key),
            SettingName::DailyAgentRules => {
                SettingChange::DailyAgentRules(self.terminal.daily_agent_rules)
            }
            SettingName::FullScreenFunctionKeys => {
                SettingChange::FullScreenFunctionKeys(self.terminal.full_screen_function_keys)
            }
            SettingName::CopyOnSelect => SettingChange::CopyOnSelect(self.mouse.copy_on_select),
            SettingName::RightClick => SettingChange::RightClick(self.mouse.right_click),
            SettingName::CtrlCCopies => SettingChange::CtrlCCopies(self.mouse.ctrl_c_copies),
            SettingName::WarnBeforePasting => {
                SettingChange::WarnBeforePasting(self.mouse.warn_before_pasting)
            }
            SettingName::CommandAlerts => SettingChange::CommandAlerts(self.alerts.commands),
            SettingName::CommandAlertsFrom => {
                SettingChange::CommandAlertsFrom(self.alerts.commands_from_seconds)
            }
            SettingName::Sound => SettingChange::Sound(self.alerts.sound),
            SettingName::PromptParts => SettingChange::PromptParts(prompt.parts.clone()),
            SettingName::PromptLines => SettingChange::PromptLines(prompt.lines),
            SettingName::PromptSymbol => SettingChange::PromptSymbol(prompt.symbol.clone()),
            SettingName::PromptEmptyLine => SettingChange::PromptEmptyLine(prompt.empty_line),
            SettingName::PromptFolder => SettingChange::PromptFolder(prompt.folder),
            SettingName::PromptTimeFrom => SettingChange::PromptTimeFrom(prompt.time_from_seconds),
        }
    }

    pub fn change_to_default(
        &self,
        name: SettingName,
        platform: Platform,
    ) -> Option<SettingChange> {
        let default = Self::default().change_to_value_of(name, platform);
        let is_changed = self.change_to_value_of(name, platform) != default;
        is_changed.then_some(default)
    }

    pub fn changes_to_default_part(&self, part: PromptPart) -> Vec<SettingChange> {
        let is_shown_by_default = PromptSettings::default().shows(part);
        let has_other_visibility = self.prompt.shows(part) != is_shown_by_default;
        let shown =
            has_other_visibility.then_some(SettingChange::PromptPartShown(PromptPartShown {
                part,
                is_shown: is_shown_by_default,
            }));
        let has_other_colour = self.prompt.colors.contains_key(&part);
        let colour =
            has_other_colour.then_some(SettingChange::PromptPartColour(PromptPartColour {
                part,
                colour: None,
            }));
        shown.into_iter().chain(colour).collect()
    }

    pub fn changes_to_theme_colours(&self) -> Vec<SettingChange> {
        self.colors
            .keys()
            .map(|role| {
                SettingChange::Colour(ColourChange {
                    role: *role,
                    colour: None,
                })
            })
            .collect()
    }
}
