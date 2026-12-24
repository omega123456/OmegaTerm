use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::contract::activity::ExitStatus;
use crate::contract::colour_roles::ColourRole;
use crate::contract::remote::ServerName;
use crate::project::{HOME_MARK, readable};
use crate::terminal::styled_text::StyledText;

const ADMINISTRATOR: &str = "root";
const FOLDER_SEPARATOR: char = '/';
const FAILURE_MARK: &str = "✘";
const PROMPT_MARKS_OF_BASH: [char; 2] = ['\x01', '\x02'];

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PromptServer {
    pub name: ServerName,
    pub user: String,
    pub account_here: String,
}

impl PromptServer {
    fn text(&self) -> String {
        if self.has_usual_user() {
            return self.name.to_string();
        }
        self.with_user(&self.user)
    }

    fn with_user(&self, user: &str) -> String {
        format!("{}@{}", readable(OsStr::new(user)), self.name)
    }

    fn has_usual_user(&self) -> bool {
        let is_same_account = self.user.eq_ignore_ascii_case(&self.account_here);
        is_same_account && self.user != ADMINISTRATOR
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PromptFacts {
    pub server: Option<PromptServer>,
    pub switched_user: Option<String>,
    pub folder: PathBuf,
    pub home: PathBuf,
    pub branch: Option<String>,
    pub last_status: Option<ExitStatus>,
    pub shell_prompt: String,
    pub is_elsewhere: bool,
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
        if let Some(place) = self.user_and_server() {
            prompt.add_coloured(&place, ColourRole::FishColorHost);
            prompt.add_coloured(" ", ColourRole::Foreground);
        }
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

    fn user_and_server(&self) -> Option<String> {
        let server = self.server.as_ref();
        let Some(user) = &self.switched_user else {
            return server.map(PromptServer::text);
        };
        let shown_user = readable(OsStr::new(user));
        Some(server.map_or(shown_user, |server| server.with_user(user)))
    }

    fn short_folder(&self) -> String {
        if self.is_elsewhere {
            return short_folder_elsewhere(&self.folder, &self.home);
        }
        let Ok(inside_home) = self.folder.strip_prefix(&self.home) else {
            return readable(self.folder.as_os_str());
        };
        let is_home = inside_home.as_os_str().is_empty();
        if is_home {
            return HOME_MARK.into();
        }
        readable(Path::new(HOME_MARK).join(inside_home).as_os_str())
    }
}

pub fn short_folder_elsewhere(folder: &Path, home: &Path) -> String {
    let folder = with_slashes(folder);
    let home = with_slashes(home);
    let inside_home = folder
        .strip_prefix(&home)
        .filter(|rest| rest.is_empty() || rest.starts_with(FOLDER_SEPARATOR))
        .filter(|_| !home.is_empty());
    inside_home.map_or_else(|| folder.clone(), |rest| format!("{HOME_MARK}{rest}"))
}

fn with_slashes(folder: &Path) -> String {
    readable(folder.as_os_str()).replace('\\', "/")
}
