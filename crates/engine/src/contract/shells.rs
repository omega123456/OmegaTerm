use std::fmt;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::identifiers::PaneId;
use super::layout::PaneAgent;

const WSL_PREFIX: &str = "wsl:";
const WSL_LABEL_ENDING: &str = " (WSL)";

named_choices! {
    pub enum Platform {
        Mac => "mac",
        Windows => "windows",
    }
}

impl Platform {
    pub const fn current() -> Self {
        if cfg!(windows) {
            return Self::Windows;
        }
        Self::Mac
    }
}

#[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(into = "String", try_from = "String")]
pub enum ShellId {
    Zsh,
    Bash,
    Fish,
    PowerShell,
    PowerShell7,
    Cmd,
    GitBash,
    Wsl(String),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CommandLineKind {
    HiddenFish,
    OwnFish,
    Plain,
}

impl ShellId {
    const WITH_A_FIXED_LABEL: [Self; 7] = [
        Self::Zsh,
        Self::Bash,
        Self::Fish,
        Self::PowerShell,
        Self::PowerShell7,
        Self::Cmd,
        Self::GitBash,
    ];

    pub const fn system_default(platform: Platform) -> Self {
        match platform {
            Platform::Mac => Self::Zsh,
            Platform::Windows => Self::PowerShell,
        }
    }

    pub const fn platform(&self) -> Platform {
        match self {
            Self::Zsh | Self::Bash | Self::Fish => Platform::Mac,
            Self::PowerShell | Self::PowerShell7 | Self::Cmd | Self::GitBash | Self::Wsl(_) => {
                Platform::Windows
            }
        }
    }

    pub const fn command_line(&self) -> CommandLineKind {
        match self {
            Self::Zsh
            | Self::Bash
            | Self::PowerShell
            | Self::PowerShell7
            | Self::Cmd
            | Self::Wsl(_) => CommandLineKind::HiddenFish,
            Self::Fish => CommandLineKind::OwnFish,
            Self::GitBash => CommandLineKind::Plain,
        }
    }

    pub fn label(&self) -> String {
        match self {
            Self::PowerShell => "PowerShell".into(),
            Self::PowerShell7 => "PowerShell 7".into(),
            Self::GitBash => "Git Bash".into(),
            Self::Wsl(distribution) => format!("{distribution}{WSL_LABEL_ENDING}"),
            Self::Zsh | Self::Bash | Self::Fish | Self::Cmd => self.to_string(),
        }
    }

    pub fn is_label(name: &str) -> bool {
        let is_a_linux_system = name
            .strip_suffix(WSL_LABEL_ENDING)
            .is_some_and(|distribution| !distribution.is_empty());
        is_a_linux_system
            || Self::WITH_A_FIXED_LABEL
                .iter()
                .any(|shell| shell.label() == name)
    }
}

impl fmt::Display for ShellId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Zsh => formatter.write_str("zsh"),
            Self::Bash => formatter.write_str("bash"),
            Self::Fish => formatter.write_str("fish"),
            Self::PowerShell => formatter.write_str("powershell"),
            Self::PowerShell7 => formatter.write_str("pwsh"),
            Self::Cmd => formatter.write_str("cmd"),
            Self::GitBash => formatter.write_str("git_bash"),
            Self::Wsl(distribution) => write!(formatter, "{WSL_PREFIX}{distribution}"),
        }
    }
}

#[derive(Clone, Debug, Eq, Error, PartialEq)]
#[error("there is no shell called \"{0}\"")]
pub struct UnknownShell(pub String);

impl TryFrom<String> for ShellId {
    type Error = UnknownShell;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        if let Some(distribution) = wsl_distribution(&name) {
            return Ok(Self::Wsl(distribution.into()));
        }
        match name.as_str() {
            "zsh" => Ok(Self::Zsh),
            "bash" => Ok(Self::Bash),
            "fish" => Ok(Self::Fish),
            "powershell" => Ok(Self::PowerShell),
            "pwsh" => Ok(Self::PowerShell7),
            "cmd" => Ok(Self::Cmd),
            "git_bash" => Ok(Self::GitBash),
            _ => Err(UnknownShell(name)),
        }
    }
}

fn wsl_distribution(name: &str) -> Option<&str> {
    name.strip_prefix(WSL_PREFIX)
        .filter(|distribution| !distribution.is_empty())
}

impl From<ShellId> for String {
    fn from(shell: ShellId) -> Self {
        shell.to_string()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShellDescription {
    pub id: ShellId,
    pub program: PathBuf,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PaneLaunch {
    pub pane: PaneId,
    pub shell: ShellId,
    pub folder: PathBuf,
    pub first_command: Option<String>,
    pub resumed_agent: Option<PaneAgent>,
    pub is_agent_wanted_now: bool,
}
