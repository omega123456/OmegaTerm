use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::application::command_palette::PaletteOnlyAction;
use crate::application::state::Application;
use crate::settings_panel;

use super::action_rows::words_related_to;

const WORDS_RELATED_TO_A_NEW_TAB: &str = "open shell terminal";

#[derive(Clone, Debug)]
pub(super) struct PaletteOnlyRow {
    pub action: PaletteOnlyAction,
    pub name: String,
}

impl PaletteOnlyRow {
    pub fn all_in(application: &Application) -> impl Iterator<Item = Self> {
        let shells = application.shells().installed().iter();
        let new_tabs = shells.map(|shell| Self::new_tab(&shell.id));
        let settings_pages = SettingsPage::ALL.iter().copied().map(Self::settings_page);
        new_tabs.chain(settings_pages)
    }

    fn new_tab(shell: &ShellId) -> Self {
        Self {
            action: PaletteOnlyAction::NewTab(shell.clone()),
            name: format!("New {} tab", shell.label()),
        }
    }

    fn settings_page(page: SettingsPage) -> Self {
        Self {
            action: PaletteOnlyAction::SettingsPage(page),
            name: format!("Settings: {}", settings_panel::label_of(page)),
        }
    }

    pub fn related_texts(&self) -> Vec<String> {
        match self.action {
            PaletteOnlyAction::NewTab(_) => vec![WORDS_RELATED_TO_A_NEW_TAB.into()],
            PaletteOnlyAction::SettingsPage(page) => vec![
                words_related_to(ShortcutAction::Settings).into(),
                words_about(page).into(),
            ],
        }
    }
}

const fn words_about(page: SettingsPage) -> &'static str {
    match page {
        SettingsPage::General => "default shell",
        SettingsPage::Look => "theme colour font",
        SettingsPage::Keys => "shortcuts",
        SettingsPage::Alerts => "notifications sound",
        SettingsPage::Prompt | SettingsPage::Mouse => "",
    }
}
