use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, LazyLock, Mutex, OnceLock, PoisonError};

use crate::terminal::programs::StartedPrograms;

const LIST_COMMANDS: &str = "Get-Command -CommandType Cmdlet,Function,Alias -ErrorAction Ignore | ForEach-Object { $_.Name }";

type ListedCommands = Arc<OnceLock<Vec<String>>>;

static LISTED: LazyLock<Mutex<HashMap<ModuleSearch, ListedCommands>>> =
    LazyLock::new(Mutex::default);

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct ModuleSearch {
    pub power_shell: PathBuf,
    pub home: PathBuf,
    pub module_path: String,
}

impl ModuleSearch {
    pub fn commands(&self) -> Vec<String> {
        let listed = {
            let mut all_listed = LISTED.lock().unwrap_or_else(PoisonError::into_inner);
            Arc::clone(all_listed.entry(self.clone()).or_default())
        };
        listed.get_or_init(|| self.list_or_warn()).clone()
    }

    fn list_or_warn(&self) -> Vec<String> {
        self.list().unwrap_or_else(|error| {
            log::warn!("the commands of PowerShell's modules could not be listed: {error}");
            Vec::new()
        })
    }

    fn list(&self) -> io::Result<Vec<String>> {
        let mut command = Command::new(&self.power_shell);
        command
            .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command"])
            .arg(LIST_COMMANDS)
            .env("USERPROFILE", &self.home)
            .env("PSModulePath", &self.module_path)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        run_unnoticed(&mut command);
        let listing = command.spawn()?;
        let _ends_with_omega_term = StartedPrograms::of_shell(listing.id())?;
        let answer = listing.wait_with_output()?;
        Ok(String::from_utf8_lossy(&answer.stdout)
            .lines()
            .map(|line| line.trim().to_owned())
            .filter(|name| is_readable(name))
            .collect())
    }
}

fn is_readable(name: &str) -> bool {
    !name.is_empty() && !name.contains(char::REPLACEMENT_CHARACTER)
}

#[cfg(windows)]
fn run_unnoticed(command: &mut Command) {
    use std::os::windows::process::CommandExt;

    use windows::Win32::System::Threading::{BELOW_NORMAL_PRIORITY_CLASS, CREATE_NO_WINDOW};

    command.creation_flags((CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS).0);
}

#[cfg(unix)]
const fn run_unnoticed(_command: &mut Command) {}
