use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::agents::conversations::is_usable;

const SESSION_PLACE: &str = "{session}";
const OPTION_PREFIX: char = '-';

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackgroundRules {
    attach: String,
    records: String,
    transcripts: String,
    states: String,
}

impl BackgroundRules {
    pub fn arguments_to_attach(&self, session: &str) -> String {
        self.attach.replace(SESSION_PLACE, session)
    }

    pub fn session_attached_with(&self, arguments: &[String]) -> Option<String> {
        let words: Vec<&str> = arguments
            .iter()
            .map(String::as_str)
            .take_while(|word| !word.starts_with(OPTION_PREFIX))
            .collect();
        let wanted: Vec<&str> = self.attach.split_whitespace().collect();
        let place = wanted.iter().position(|word| *word == SESSION_PLACE)?;
        words
            .windows(wanted.len())
            .map(|found| (found, found[place]))
            .find(|(found, session)| is_usable(session) && self.is_attaching(found, session))
            .map(|(_, session)| session.to_owned())
    }

    fn is_attaching(&self, words: &[&str], session: &str) -> bool {
        words.join(" ") == self.arguments_to_attach(session)
    }

    pub(super) fn records_in(&self, login_folder: &Path) -> PathBuf {
        login_folder.join(&self.records)
    }

    pub(super) fn transcripts_in(&self, login_folder: &Path) -> PathBuf {
        login_folder.join(&self.transcripts)
    }

    pub(super) fn state_of(&self, session: &str, login_folder: &Path) -> PathBuf {
        login_folder.join(self.states.replace(SESSION_PLACE, session))
    }
}
