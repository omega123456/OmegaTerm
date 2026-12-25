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
use super::yaml_settings::changed_yaml;
use crate::contract::shells::Platform;
use crate::settings::replace_file::replace_file;

const TOML_EXTENSION: &str = "toml";
const YAML_EXTENSION: &str = "yaml";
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

#[derive(Default)]
struct PlannedEdits {
    edits: Vec<FileEdit>,
}

impl PlannedEdits {
    fn edit_of(&mut self, file: PathBuf) -> Result<&mut FileEdit, HookProblem> {
        let known = self.edits.iter().position(|edit| edit.file == file);
        let position = known.unwrap_or(self.edits.len());
        if known.is_none() {
            let text = text_of(&file)?;
            self.edits.push(FileEdit {
                file,
                before: text.clone(),
                after: text,
            });
        }
        Ok(&mut self.edits[position])
    }
}

struct ChangeInLogin<'hook> {
    installer: &'hook HookInstaller<'hook>,
    login_folder: &'hook Path,
    change: HookChange,
}

impl HookInstaller<'_> {
    pub fn change_in(&self, login_folder: &Path, change: HookChange) -> Result<(), HookProblem> {
        if !login_folder.is_dir() {
            return Ok(());
        }
        let work = ChangeInLogin {
            installer: self,
            login_folder,
            change,
        };
        let mut planned = PlannedEdits::default();
        let files = self.rules.files.iter();
        for rules in files.filter(|rules| rules.belongs_on(Platform::current())) {
            let edit = planned.edit_of(login_folder.join(&rules.file))?;
            edit.after = work.own_file_after(edit, rules)?;
        }
        for rules in &self.rules.entries {
            let edit = planned.edit_of(login_folder.join(&rules.file))?;
            edit.after = work.settings_after(edit, rules)?;
        }
        planned
            .edits
            .iter()
            .try_for_each(|edit| edit.carry_out(login_folder))
    }

    fn filled_template(&self, name: &str) -> Result<String, HookProblem> {
        let file = self.templates.join(name);
        let template =
            fs::read_to_string(&file).map_err(|reason| HookProblem::NotSaved { file, reason })?;
        Ok(self.text.fill(&template))
    }
}

impl ChangeInLogin<'_> {
    fn own_file_after(
        &self,
        edit: &FileEdit,
        rules: &OwnFileRules,
    ) -> Result<Option<String>, HookProblem> {
        let is_foreign = edit
            .before
            .as_ref()
            .is_some_and(|text| !self.installer.text.is_in(text));
        if is_foreign {
            return Err(HookProblem::UnexpectedFile(edit.file.clone()));
        }
        let is_wanted = match self.change {
            HookChange::Add => true,
            HookChange::Update => edit.before.is_some(),
            HookChange::Remove => false,
        };
        is_wanted
            .then(|| self.installer.filled_template(&rules.template))
            .transpose()
    }

    fn settings_after(
        &self,
        edit: &FileEdit,
        rules: &EntryRules,
    ) -> Result<Option<String>, HookProblem> {
        let is_waiting = rules
            .not_created_beside
            .as_ref()
            .is_some_and(|other| self.login_folder.join(other).exists());
        let may_create = self.change == HookChange::Add && !is_waiting;
        if edit.after.is_none() && !may_create {
            return Ok(None);
        }
        let entry = serde_json::from_str(&self.installer.text.fill(&rules.entry))
            .map_err(|_| HookProblem::UnexpectedFile(edit.file.clone()))?;
        let change = ListChange {
            list: &rules.list,
            entry: &entry,
            text: self.installer.text,
            change: self.change,
        };
        let text = edit.after.as_deref().unwrap_or(&rules.new_file);
        changed_settings(&edit.file, text, &change)
            .map(Some)
            .map_err(|problem| problem_with(&edit.file, problem))
    }
}

impl FileEdit {
    fn carry_out(&self, login_folder: &Path) -> Result<(), HookProblem> {
        if self.before == self.after {
            return Ok(());
        }
        let done = self
            .after
            .as_ref()
            .map_or_else(|| self.remove(login_folder), |text| write(&self.file, text));
        done.map_err(|reason| HookProblem::NotSaved {
            file: self.file.clone(),
            reason,
        })
    }

    fn remove(&self, login_folder: &Path) -> io::Result<()> {
        fs::remove_file(&self.file)?;
        self.file
            .ancestors()
            .skip(1)
            .take_while(|folder| is_inside_own_folder(folder, login_folder))
            .take_while(|folder| fs::remove_dir(folder).is_ok())
            .for_each(drop);
        Ok(())
    }
}

fn is_inside_own_folder(folder: &Path, login_folder: &Path) -> bool {
    let inside_login = folder.strip_prefix(login_folder).unwrap_or(Path::new(""));
    inside_login
        .iter()
        .any(|name| name.to_string_lossy().starts_with(OWN_FOLDER_PREFIX))
}

fn changed_settings(
    file: &Path,
    text: &str,
    change: &ListChange<'_>,
) -> Result<String, ListProblem> {
    let extension = file.extension().unwrap_or_default();
    match extension.to_string_lossy().as_ref() {
        TOML_EXTENSION => changed_toml(text, change),
        YAML_EXTENSION => changed_yaml(text, change),
        _ => changed_json(text, change),
    }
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
