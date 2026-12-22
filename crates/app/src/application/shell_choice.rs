use omegaterm_engine::contract::problems::SettingsProblem;
use omegaterm_engine::contract::shells::{ShellDescription, ShellId};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShellChoice {
    wanted: ShellId,
    installed: Vec<ShellDescription>,
}

impl ShellChoice {
    pub const fn new(wanted: ShellId, installed: Vec<ShellDescription>) -> Self {
        Self { wanted, installed }
    }

    pub fn with_wanted(self, wanted: ShellId) -> Self {
        Self { wanted, ..self }
    }

    pub fn with_installed(self, installed: Vec<ShellDescription>) -> Self {
        Self { installed, ..self }
    }

    pub fn installed(&self) -> &[ShellDescription] {
        &self.installed
    }

    pub fn usable(&self) -> ShellId {
        if self.is_wanted_installed() {
            return self.wanted.clone();
        }
        ShellId::system_default(self.wanted.platform())
    }

    pub fn problem(&self) -> Option<SettingsProblem> {
        if self.is_wanted_installed() {
            return None;
        }
        let wanted = self.wanted.label();
        let used = self.usable().label();
        Some(SettingsProblem {
            line: None,
            message: format!("{wanted} isn't installed, so new tabs open {used}."),
        })
    }

    fn is_wanted_installed(&self) -> bool {
        let is_system_default = self.wanted == ShellId::system_default(self.wanted.platform());
        is_system_default || self.installed.iter().any(|shell| shell.id == self.wanted)
    }
}
