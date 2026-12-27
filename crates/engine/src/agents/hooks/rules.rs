use serde::Deserialize;

use crate::contract::shells::Platform;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HookRules {
    #[serde(default)]
    pub conversation: Vec<String>,
    #[serde(default)]
    pub required: Vec<String>,
    #[serde(default)]
    pub not_with: Vec<String>,
    #[serde(default)]
    pub answers_with_json: bool,
    #[serde(default)]
    pub asks_for_approval: bool,
    #[serde(default)]
    pub drops_variables: bool,
    #[serde(default)]
    pub folder_report: Option<FolderReport>,
    #[serde(default)]
    pub main_conversation: Option<MainConversation>,
    #[serde(default)]
    pub files: Vec<OwnFileRules>,
    #[serde(default)]
    pub entries: Vec<EntryRules>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum FolderReport {
    Argument,
    Claude,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MainConversation {
    pub called: String,
    pub belongs_to: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnFileRules {
    pub file: String,
    pub template: String,
    #[serde(default)]
    pub only_on: Option<Platform>,
}

impl OwnFileRules {
    pub fn belongs_on(&self, platform: Platform) -> bool {
        self.only_on.is_none_or(|only| only == platform)
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntryRules {
    pub file: String,
    pub list: Vec<String>,
    pub entry: String,
    #[serde(default)]
    pub not_created_beside: Option<String>,
    #[serde(default)]
    pub new_file: String,
}
