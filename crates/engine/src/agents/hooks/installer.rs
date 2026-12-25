use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use thiserror::Error;

use super::hook_text::HookText;
use super::json_settings::changed_json;
use super::rules::{EntryRules, HookRules, OwnFileRules};
pub use super::settings_list::HookChange;
use super::settings_list::{ListChange, ListProblem};
use super::toml_settings::changed_toml;
use crate::settings::replace_file::replace_file;

const TOML_EXTENSION: &str = "toml";
const OWN_FOLDER_PREFIX: &str = "omegaterm";

#[derive(Debug, Error)]
pub enum HookProblem {
    #[error("{} has a mistake in it, so it was left as it is", .0.display())]
    DamagedFile(PathBuf),
    #[error("{} isn't written as expected, so it was left as it is", .0.display())]
    UnexpectedFile(PathBuf),
    #[error("{} can't be changed: {reason}", .file.display())]
    NotSaved { file: PathBuf, reason: io::Error },
}

pub struct HookInstaller<'hook> {
    pub rules: &'hook HookRules,
    pub templates: &'hook Path,
    pub text: &'hook HookText,
}

struct FileEdit {
    file: PathBuf,
    before: Option<String>,
    after: Option<String>,
}

impl HookInstaller<'_> {
    pub fn change_in(&self, login_folder: &Path, change: HookChange) -> Result<(), HookProblem> {
        if !login_folder.is_dir() {
            return Ok(());
        }
        let place = Place {
            login_folder,
            change,
        };
        let own_files = self
            .rules
            .files
            .iter()
            .map(|rules| self.own_file(rules, &place));
        let entries = self
            .rules
            .entries
            .iter()
            .map(|rules| self.entry(rules, &place));
        let edits: Vec<FileEdit> = own_files.chain(entries).collect::<Result<_, _>>()?;
        edits.iter().try_for_each(FileEdit::carry_out)
    }

    fn own_file(&self, rules: &OwnFileRules, place: &Place<'_>) -> Result<FileEdit, HookProblem> {
        let file = place.login_folder.join(&rules.file);
        let before = text_of(&file)?;
        let is_foreign = before.as_ref().is_some_and(|text| !self.text.is_in(text));
        if is_foreign {
            return Err(HookProblem::UnexpectedFile(file));
        }
        let is_wanted = match place.change {
            HookChange::Add => true,
            HookChange::Update => before.is_some(),
            HookChange::Remove => false,
        };
        let after = is_wanted
            .then(|| self.filled_template(&rules.template))
            .transpose()?;
        Ok(FileEdit {
            file,
            before,
            after,
        })
    }

    fn filled_template(&self, name: &str) -> Result<String, HookProblem> {
        let file = self.templates.join(name);
        let template =
            fs::read_to_string(&file).map_err(|reason| HookProblem::NotSaved { file, reason })?;
        Ok(self.text.fill(&template))
    }

    fn entry(&self, rules: &EntryRules, place: &Place<'_>) -> Result<FileEdit, HookProblem> {
        let file = place.login_folder.join(&rules.file);
        let before = text_of(&file)?;
        let is_waiting = rules
            .not_created_beside
            .as_ref()
            .is_some_and(|other| place.login_folder.join(other).exists());
        let may_create = place.change == HookChange::Add && !is_waiting;
        if before.is_none() && !may_create {
            return Ok(FileEdit {
                file,
                before: None,
                after: None,
            });
        }
        let entry = serde_json::from_str(&self.text.fill(&rules.entry))
            .map_err(|_| HookProblem::UnexpectedFile(file.clone()))?;
        let change = ListChange {
            list: &rules.list,
            entry: &entry,
            text: self.text,
            change: place.change,
        };
        let after = changed_settings(&file, before.as_deref().unwrap_or_default(), &change)
            .map_err(|problem| problem_with(&file, problem))?;
        Ok(FileEdit {
            file,
            before,
            after: Some(after),
        })
    }
}

struct Place<'hook> {
    login_folder: &'hook Path,
    change: HookChange,
}

impl FileEdit {
    fn carry_out(&self) -> Result<(), HookProblem> {
        if self.before == self.after {
            return Ok(());
        }
        let done = self
            .after
            .as_ref()
            .map_or_else(|| remove(&self.file), |text| write(&self.file, text));
        done.map_err(|reason| HookProblem::NotSaved {
            file: self.file.clone(),
            reason,
        })
    }
}

fn changed_settings(
    file: &Path,
    text: &str,
    change: &ListChange<'_>,
) -> Result<String, ListProblem> {
    let is_toml = file
        .extension()
        .is_some_and(|extension| extension == TOML_EXTENSION);
    if is_toml {
        return changed_toml(text, change);
    }
    changed_json(text, change)
}

fn problem_with(file: &Path, problem: ListProblem) -> HookProblem {
    match problem {
        ListProblem::Damaged => HookProblem::DamagedFile(file.into()),
        ListProblem::OtherShape => HookProblem::UnexpectedFile(file.into()),
    }
}

fn text_of(file: &Path) -> Result<Option<String>, HookProblem> {
    let is_missing = fs::symlink_metadata(file).is_err();
    if is_missing {
        return Ok(None);
    }
    fs::read_to_string(file)
        .map(Some)
        .map_err(|reason| HookProblem::NotSaved {
            file: file.into(),
            reason,
        })
}

fn write(file: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    replace_file(file, text)
}

fn remove(file: &Path) -> io::Result<()> {
    fs::remove_file(file)?;
    let own_folder = file.parent().filter(|folder| {
        let name = folder.file_name().unwrap_or_default();
        name.to_string_lossy().starts_with(OWN_FOLDER_PREFIX)
    });
    own_folder.map_or(Ok(()), fs::remove_dir)
}
