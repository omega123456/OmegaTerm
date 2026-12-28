use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::agents::conversations::is_usable;

const SESSION_PLACE: &str = "{session}";

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackgroundRules {
    attach: String,
    records: String,
    transcripts: String,
    states: String,
    title_of_list: String,
    marks_before_title: String,
}

impl BackgroundRules {
    pub fn arguments_to_attach(&self, session: &str) -> String {
        self.attach.replace(SESSION_PLACE, session)
    }

    pub fn session_attached_with(&self, arguments: &[String]) -> Option<String> {
        let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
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

    pub(super) fn is_title_of_list(&self, title: &str) -> bool {
        self.names_in_title(title)
            .contains(&self.title_of_list.as_str())
    }

    pub(super) fn names_in_title<'title>(&self, title: &'title str) -> Vec<&'title str> {
        let whole_title = title.trim();
        [Some(whole_title), self.name_after_mark(whole_title)]
            .into_iter()
            .flatten()
            .collect()
    }

    fn name_after_mark<'title>(&self, title: &'title str) -> Option<&'title str> {
        let name = title.strip_prefix(|start| self.marks_before_title.contains(start))?;
        let is_apart = name.starts_with(char::is_whitespace);
        is_apart.then(|| name.trim_start())
    }

    pub(super) fn states_in(&self, login_folder: &Path) -> Option<PathBuf> {
        let (folder, _) = self.states.split_once(SESSION_PLACE)?;
        Some(login_folder.join(folder))
    }

    pub(super) fn state_of(&self, session: &str, login_folder: &Path) -> PathBuf {
        login_folder.join(self.states.replace(SESSION_PLACE, session))
    }
}
