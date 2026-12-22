use std::path::{Path, PathBuf};

use crate::contract::activity::ExitStatus;
use crate::contract::colour_roles::ColourRole;
use crate::terminal::styled_text::StyledText;

const HOME_MARK: &str = "~";
const FAILURE_MARK: &str = "✘";
const PROMPT_MARKS_OF_BASH: [char; 2] = ['\x01', '\x02'];

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PromptFacts {
    pub folder: PathBuf,
    pub home: PathBuf,
    pub branch: Option<String>,
    pub last_status: Option<ExitStatus>,
    pub shell_prompt: String,
}

impl PromptFacts {
    pub fn text(&self) -> String {
        if !self.shell_prompt.is_empty() {
            return self.shell_prompt.replace(PROMPT_MARKS_OF_BASH, "");
        }
        self.own_prompt()
    }

    fn own_prompt(&self) -> String {
        let mut prompt = StyledText::default();
        prompt.add_coloured(&self.short_folder(), ColourRole::FishColorCwd);
        if let Some(branch) = &self.branch {
            prompt.add_coloured(&format!(" {branch}"), ColourRole::Magenta);
        }
        if let Some(failure) = self.last_status.filter(|status| !status.is_success()) {
            let mark = format!(" {FAILURE_MARK} {}", failure.0);
            prompt.add_coloured(&mark, ColourRole::FishColorStatus);
        }
        format!("{}\n", prompt.finish())
    }

    fn short_folder(&self) -> String {
        let Ok(inside_home) = self.folder.strip_prefix(&self.home) else {
            return readable(&self.folder);
        };
        let is_home = inside_home.as_os_str().is_empty();
        if is_home {
            return HOME_MARK.into();
        }
        readable(&Path::new(HOME_MARK).join(inside_home))
    }
}

fn readable(folder: &Path) -> String {
    folder
        .to_string_lossy()
        .chars()
        .filter(|character| !character.is_control())
        .collect()
}
