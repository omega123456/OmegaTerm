use serde::{Deserialize, Serialize};

named_choices! {
    #[derive(Default)]
    pub enum SettingsPage {
        #[default]
        General => "general",
        Look => "look",
        Prompt => "prompt",
        Keys => "keys",
        Mouse => "mouse",
        Alerts => "alerts",
    }
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct RememberedState {
    pub history_imported: bool,
    pub tips_shown: bool,
    pub notifications_declined: bool,
    pub last_settings_page: SettingsPage,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RememberRequest {
    HistoryImported,
    TipsShown,
    NotificationsDeclined,
    LastSettingsPage(SettingsPage),
}
