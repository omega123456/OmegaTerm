use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::contract::shells::{Platform, ShellDescription, ShellId};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PlacesToLook {
    pub program_folders: Vec<PathBuf>,
    pub windows_folder: PathBuf,
    pub installed_programs: Vec<PathBuf>,
    pub linux_distributions: Vec<String>,
}

const USUAL_MAC_FOLDERS: [&str; 4] = ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"];
const FOLDERS_OF_INSTALLED_PROGRAMS: [&str; 3] =
    ["ProgramFiles", "ProgramFiles(x86)", "LocalAppData"];
const WINDOWS_FOLDER_VARIABLE: &str = "SystemRoot";
const GIT_BASH_PLACES: [&str; 2] = ["Git/bin/bash.exe", "Programs/Git/bin/bash.exe"];
const POWERSHELL_7_PLACE: &str = "PowerShell/7/pwsh.exe";
const SYSTEM_FOLDER: &str = "System32";
const POWERSHELL_PLACE: &str = "WindowsPowerShell/v1.0/powershell.exe";

impl PlacesToLook {
    pub fn on_this_computer() -> Self {
        let search_path = env::var_os("PATH").unwrap_or_default();
        let usual_folders = match Platform::current() {
            Platform::Mac => USUAL_MAC_FOLDERS.map(PathBuf::from).to_vec(),
            Platform::Windows => Vec::new(),
        };
        Self {
            program_folders: usual_folders
                .into_iter()
                .chain(env::split_paths(&search_path))
                .collect(),
            windows_folder: env::var_os(WINDOWS_FOLDER_VARIABLE)
                .map(PathBuf::from)
                .unwrap_or_default(),
            installed_programs: FOLDERS_OF_INSTALLED_PROGRAMS
                .iter()
                .filter_map(env::var_os)
                .map(PathBuf::from)
                .collect(),
            linux_distributions: linux_distributions(),
        }
    }

    pub fn shells(&self, platform: Platform) -> Vec<ShellDescription> {
        match platform {
            Platform::Mac => self.mac_shells(),
            Platform::Windows => self.windows_shells(),
        }
    }

    pub fn find(&self, shell: &ShellId) -> Option<ShellDescription> {
        self.shells(shell.platform())
            .into_iter()
            .find(|found| found.id == *shell)
    }

    fn mac_shells(&self) -> Vec<ShellDescription> {
        [ShellId::Zsh, ShellId::Bash, ShellId::Fish]
            .into_iter()
            .filter_map(|id| {
                let program = self.program(&id.to_string())?;
                Some(ShellDescription { id, program })
            })
            .collect()
    }

    fn windows_shells(&self) -> Vec<ShellDescription> {
        let system = self.windows_folder.join(SYSTEM_FOLDER);
        let found = [
            described(ShellId::PowerShell, existing(system.join(POWERSHELL_PLACE))),
            described(ShellId::PowerShell7, self.power_shell_7()),
            described(ShellId::Cmd, existing(system.join("cmd.exe"))),
            described(ShellId::GitBash, self.git_bash()),
        ];
        let linux = existing(system.join("wsl.exe"));
        let distributions = self
            .linux_distributions
            .iter()
            .filter_map(|name| described(ShellId::Wsl(name.clone()), linux.clone()));
        found.into_iter().flatten().chain(distributions).collect()
    }

    fn power_shell_7(&self) -> Option<PathBuf> {
        self.installed(POWERSHELL_7_PLACE)
            .or_else(|| self.program("pwsh.exe"))
    }

    fn git_bash(&self) -> Option<PathBuf> {
        GIT_BASH_PLACES
            .iter()
            .find_map(|place| self.installed(place))
            .or_else(|| self.git_bash_beside_git())
    }

    fn git_bash_beside_git(&self) -> Option<PathBuf> {
        let git = self.program("git.exe")?;
        let git_folder = git.parent()?.parent()?;
        existing(git_folder.join("bin/bash.exe"))
    }

    fn installed(&self, place: &str) -> Option<PathBuf> {
        self.installed_programs
            .iter()
            .find_map(|folder| existing(folder.join(place)))
    }

    fn program(&self, name: &str) -> Option<PathBuf> {
        self.program_folders
            .iter()
            .find_map(|folder| existing(folder.join(name)))
    }
}

fn existing(program: PathBuf) -> Option<PathBuf> {
    is_installed(&program).then_some(program)
}

pub fn is_installed(program: &Path) -> bool {
    fs::symlink_metadata(program).is_ok_and(|details| !details.is_dir())
}

fn described(id: ShellId, program: Option<PathBuf>) -> Option<ShellDescription> {
    program.map(|program| ShellDescription { id, program })
}

#[cfg(unix)]
const fn linux_distributions() -> Vec<String> {
    Vec::new()
}

#[cfg(windows)]
fn linux_distributions() -> Vec<String> {
    super::linux_distributions::installed()
}
