use serde::Deserialize;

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
    pub files: Vec<OwnFileRules>,
    #[serde(default)]
    pub entries: Vec<EntryRules>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnFileRules {
    pub file: String,
    pub template: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntryRules {
    pub file: String,
    pub list: Vec<String>,
    pub entry: String,
    #[serde(default)]
    pub not_created_beside: Option<String>,
}
