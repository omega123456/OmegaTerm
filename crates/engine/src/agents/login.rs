use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

const HOME_MARK: &str = "~";

pub type Variables = BTreeMap<String, String>;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoginRules {
    folder: String,
    #[serde(default)]
    windows_folder: Option<String>,
    #[serde(default)]
    variables: Vec<LoginVariable>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LoginVariable {
    name: String,
    #[serde(default)]
    inside: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Login {
    pub folder: PathBuf,
    pub is_default: bool,
}

impl LoginRules {
    pub fn default_folder(&self, home: &Path) -> PathBuf {
        let windows_folder = self.windows_folder.as_ref().filter(|_| cfg!(windows));
        home.join(windows_folder.unwrap_or(&self.folder))
    }

    pub fn folder_variable(&self) -> Option<&str> {
        self.variables
            .iter()
            .find(|variable| variable.inside.is_empty())
            .map(|variable| variable.name.as_str())
    }

    pub fn login_in(&self, folder: PathBuf, home: &Path) -> Login {
        Login {
            is_default: folder == self.default_folder(home),
            folder,
        }
    }

    pub fn login_with(&self, variables: &Variables, home: &Path) -> Login {
        let folder = self
            .variables
            .iter()
            .find_map(|variable| variable.folder_in(variables, home))
            .unwrap_or_else(|| self.default_folder(home));
        self.login_in(folder, home)
    }
}

impl Login {
    pub fn own_folder(&self) -> Option<PathBuf> {
        (!self.is_default).then(|| self.folder.clone())
    }
}

impl LoginVariable {
    fn folder_in(&self, variables: &Variables, home: &Path) -> Option<PathBuf> {
        let value = variables
            .get(&self.name)
            .filter(|value| !value.is_empty())?;
        let folder = Path::new(value)
            .strip_prefix(HOME_MARK)
            .map_or_else(|_| PathBuf::from(value), |rest| home.join(rest));
        if self.inside.is_empty() {
            return Some(folder);
        }
        Some(folder.join(&self.inside))
    }
}
