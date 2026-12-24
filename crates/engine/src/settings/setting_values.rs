use crate::contract::settings::{ColourChange, SettingChange, SettingName, Settings};
use crate::contract::shells::Platform;

impl Settings {
    pub fn change_to_value_of(&self, name: SettingName, platform: Platform) -> SettingChange {
        let Self {
            look,
            general,
            terminal,
            mouse,
            alerts,
            ..
        } = self;
        match name {
            SettingName::Theme => SettingChange::Theme(look.theme),
            SettingName::FollowSystem => SettingChange::FollowSystem(look.follow_system),
            SettingName::FontFamily => SettingChange::FontFamily(look.font_family.clone()),
            SettingName::FontSize => SettingChange::FontSize(look.font_size),
            SettingName::LineHeight => SettingChange::LineHeight(look.line_height),
            SettingName::Ligatures => SettingChange::Ligatures(look.ligatures),
            SettingName::Blur => SettingChange::Blur(look.blur),
            SettingName::Cursor => SettingChange::Cursor(look.cursor),
            SettingName::Opacity => SettingChange::Opacity(look.opacity),
            SettingName::PanePadding => SettingChange::PanePadding(look.pane_padding),
            SettingName::TabRows => SettingChange::TabRows(look.tab_rows),
            SettingName::AppZoom => SettingChange::AppZoom(look.app_zoom),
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
            SettingName::ScrollbackLines => {
                SettingChange::ScrollbackLines(terminal.scrollback_lines)
            }
            SettingName::OptionKey => SettingChange::OptionKey(terminal.option_key),
            SettingName::DailyAgentRules => {
                SettingChange::DailyAgentRules(terminal.daily_agent_rules)
            }
            SettingName::CopyOnSelect => SettingChange::CopyOnSelect(mouse.copy_on_select),
            SettingName::RightClick => SettingChange::RightClick(mouse.right_click),
            SettingName::CtrlCCopies => SettingChange::CtrlCCopies(mouse.ctrl_c_copies),
            SettingName::WarnBeforePasting => {
                SettingChange::WarnBeforePasting(mouse.warn_before_pasting)
            }
            SettingName::Sound => SettingChange::Sound(alerts.sound),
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
