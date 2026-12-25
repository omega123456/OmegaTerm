use std::collections::BTreeMap;

use serde::Deserialize;

use super::hooks::rules::HookRules;
use super::login::LoginRules;

const CONVERSATION_PLACE: &str = "{conversation}";

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResumeRules {
    #[serde(default)]
    pub program: Option<String>,
    pub arguments: String,
    #[serde(default)]
    pub arguments_by_prefix: BTreeMap<String, String>,
    pub login: LoginRules,
    #[serde(default)]
    pub keeps_own_records: bool,
    #[serde(default)]
    pub kept_flags: Vec<String>,
    #[serde(default)]
    pub kept_options: Vec<String>,
    #[serde(default)]
    pub words_for_one_answer: Vec<String>,
    #[serde(default)]
    pub hook: Option<HookRules>,
}

impl ResumeRules {
    pub fn arguments_for(&self, conversation: &str) -> String {
        let by_prefix = self
            .arguments_by_prefix
            .iter()
            .find_map(|(prefix, arguments)| {
                let rest = conversation.strip_prefix(prefix.as_str())?;
                Some(arguments.replace(CONVERSATION_PLACE, rest))
            });
        by_prefix.unwrap_or_else(|| self.arguments.replace(CONVERSATION_PLACE, conversation))
    }

    pub fn conversation_named_in(&self, words: &[String]) -> Option<String> {
        words
            .iter()
            .map(|word| self.conversation_in_word(word))
            .find(|conversation| self.is_resumed_in(words, conversation))
            .map(str::to_owned)
    }

    fn conversation_in_word<'word>(&self, word: &'word str) -> &'word str {
        let beginning = self
            .arguments
            .split_whitespace()
            .last()
            .and_then(|argument| argument.strip_suffix(CONVERSATION_PLACE))
            .unwrap_or_default();
        word.strip_prefix(beginning).unwrap_or(word)
    }

    fn is_resumed_in(&self, words: &[String], conversation: &str) -> bool {
        let arguments = self.arguments_for(conversation);
        let wanted: Vec<&str> = arguments.split_whitespace().collect();
        !wanted.is_empty() && words.windows(wanted.len()).any(|found| found == wanted)
    }

    pub fn keeps_flag(&self, name: &str) -> bool {
        self.kept_flags.iter().any(|flag| flag == name)
    }

    pub fn keeps_option(&self, name: &str) -> bool {
        self.kept_options.iter().any(|option| option == name)
    }

    pub fn asks_for_one_answer(&self, word: &str) -> bool {
        self.words_for_one_answer
            .iter()
            .any(|listed| listed == word)
    }
}
