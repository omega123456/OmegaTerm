mod changes;
mod fitting;
mod folder;
mod parts;
mod sample;
mod user;
mod written;

use std::path::PathBuf;
use std::time::Duration;

use jiff::civil::Time;

pub use self::folder::short_folder_elsewhere;
pub use self::user::{PromptUser, UserKind};
pub use self::written::{PromptWord, WrittenPrompt};
use crate::contract::activity::ExitStatus;
use crate::contract::prompt::PromptSettings;
use crate::contract::remote::ServerName;
use crate::git_changes::GitChanges;

const PROMPT_MARKS_OF_BASH: [char; 2] = ['\x01', '\x02'];

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PromptFacts {
    pub user: PromptUser,
    pub server: Option<ServerName>,
    pub folder: PathBuf,
    pub home: PathBuf,
    pub branch: Option<String>,
    pub changes: Option<GitChanges>,
    pub last_status: Option<ExitStatus>,
    pub last_duration: Option<Duration>,
    pub appeared: Option<Time>,
    pub shell_prompt: String,
    pub is_elsewhere: bool,
    pub has_something_above: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct PromptLook<'settings> {
    pub settings: &'settings PromptSettings,
    pub columns: usize,
}

impl PromptFacts {
    pub fn text(&self, look: &PromptLook<'_>) -> String {
        if !self.shell_prompt.is_empty() {
            return self.shell_prompt.replace(PROMPT_MARKS_OF_BASH, "");
        }
        self.written(look).text()
    }

    fn has_failed(&self) -> bool {
        self.last_status.is_some_and(|status| !status.is_success())
    }
}
