use std::time::Duration;

use jiff::civil::time;

use super::user::PromptUser;
use super::{PromptFacts, PromptLook, WrittenPrompt};
use crate::contract::activity::ExitStatus;
use crate::contract::prompt::{PromptPart, PromptSettings};
use crate::git_changes::GitChanges;

const SAMPLE_USER: &str = "robin";
const SAMPLE_HOME: &str = "/home/robin";
const SAMPLE_FOLDER: &str = "/home/robin/Projects/omegaTerm";
const SAMPLE_BRANCH: &str = "main";
const SAMPLE_CHANGES: GitChanges = GitChanges {
    has_changed_files: true,
    to_push: 2,
    to_pull: 0,
};
const SAMPLE_STATUS: ExitStatus = ExitStatus(127);
const SAMPLE_DURATION: Duration = Duration::from_secs(42);

impl WrittenPrompt {
    pub fn sample_of(part: PromptPart) -> Option<String> {
        let explains_itself = matches!(
            part,
            PromptPart::Username | PromptPart::Folder | PromptPart::Branch
        );
        if explains_itself {
            return None;
        }
        let others = PromptPart::ALL.iter().copied();
        let settings = PromptSettings {
            hidden: others.filter(|other| *other != part).collect(),
            ..PromptSettings::default()
        };
        let words = Self::sample(&settings).line.into_iter();
        Some(words.map(|word| word.text).collect())
    }

    pub fn sample(settings: &PromptSettings) -> Self {
        PromptFacts::sample().written(&PromptLook {
            settings,
            columns: usize::MAX,
        })
    }
}

impl PromptFacts {
    fn sample() -> Self {
        Self {
            user: PromptUser::at_home(SAMPLE_USER.into()),
            server: None,
            folder: SAMPLE_FOLDER.into(),
            home: SAMPLE_HOME.into(),
            branch: Some(SAMPLE_BRANCH.into()),
            changes: Some(SAMPLE_CHANGES),
            last_status: Some(SAMPLE_STATUS),
            last_duration: Some(SAMPLE_DURATION),
            appeared: Some(time(9, 41, 0, 0)),
            shell_prompt: String::new(),
            is_elsewhere: true,
            has_something_above: false,
        }
    }
}
