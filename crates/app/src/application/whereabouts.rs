use omegaterm_engine::contract::remote::ServerName;
use omegaterm_engine::contract::shells::ShellId;

use crate::window::shell_letters::{container_letters, letters_of};

use super::pane_state::{PART_SEPARATOR, PaneState};

const LINUX_BAND: &str = "WSL";
const SERVER_BAND: &str = "SSH";
const THIS_COMPUTER: &str = "this computer";

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Whereabouts {
    ThisComputer(ShellId),
    Linux(String),
    Server(ServerName),
}

impl Whereabouts {
    pub fn of(pane: &PaneState) -> Self {
        if let Some(server) = &pane.server {
            return Self::Server(server.clone());
        }
        Self::of_shell(&pane.shell)
    }

    pub fn of_shell(shell: &ShellId) -> Self {
        match shell {
            ShellId::Wsl(container) => Self::Linux(container.clone()),
            on_this_computer => Self::ThisComputer(on_this_computer.clone()),
        }
    }

    pub const fn is_elsewhere(&self) -> bool {
        !matches!(self, Self::ThisComputer(_))
    }

    pub const fn band(&self) -> Option<&'static str> {
        match self {
            Self::ThisComputer(_) => None,
            Self::Linux(_) => Some(LINUX_BAND),
            Self::Server(_) => Some(SERVER_BAND),
        }
    }

    pub fn short_name(&self) -> String {
        match self {
            Self::ThisComputer(shell) => letters_of(shell),
            Self::Linux(container) => container_letters(container),
            Self::Server(server) => server.to_string(),
        }
    }

    pub fn own_name(&self) -> String {
        match self {
            Self::ThisComputer(shell) => shell.label(),
            Self::Linux(container) => container.clone(),
            Self::Server(server) => server.to_string(),
        }
    }

    pub fn full_name(&self) -> String {
        match self {
            Self::ThisComputer(shell) => shell.label(),
            Self::Linux(container) => ShellId::Wsl(container.clone()).label(),
            Self::Server(server) => format!("Server {server}"),
        }
    }

    pub fn name_in_a_sentence(&self) -> String {
        match self {
            Self::ThisComputer(_) => THIS_COMPUTER.into(),
            Self::Linux(_) => self.full_name(),
            Self::Server(server) => server.to_string(),
        }
    }

    pub fn is_told_by(&self, tab_name: &str) -> bool {
        let names = [self.own_name(), self.full_name()];
        tab_name
            .split(PART_SEPARATOR)
            .any(|part| names.iter().any(|name| name == part))
    }
}
