use gpui::{AnyElement, Entity};
use omegaterm_engine::contract::settings::{SettingChange, SettingName};
use omegaterm_engine::contract::worktrees::WorktreeFolder;

use crate::application::settings_view::PanelChange;
use crate::application::state::Application;

use super::resetting::Resetting;
use super::typed_field::{InUse, TypedField, TypedFieldLook, TypedSetting};
use super::typed_row::TypedRow;

const LABEL: &str = "Worktree folder";
const EXPLANATION: &str = "Each branch gets a folder inside it. $project is the name of the repository. Without ~ or / at the start, the folder is inside the repository.";
const FIELD_WIDTH: f32 = 280.0;

#[derive(Clone, PartialEq)]
pub(super) struct WorktreeFolderText;

impl TypedSetting for WorktreeFolderText {
    type Value = WorktreeFolder;

    fn look(&self) -> TypedFieldLook {
        TypedFieldLook {
            label: LABEL.into(),
            selector: "worktree-folder".into(),
            width: FIELD_WIDTH,
        }
    }

    fn text_of(&self, folder: WorktreeFolder) -> String {
        folder.to_string()
    }

    fn read(&self, typed: &str) -> Option<WorktreeFolder> {
        WorktreeFolder::try_from(typed.to_owned()).ok()
    }

    fn change_to(&self, folder: WorktreeFolder, _application: &Application) -> PanelChange {
        PanelChange::Setting(SettingChange::WorktreeFolder(folder))
    }
}

pub(super) fn worktree_folder_in_use(application: &Application) -> InUse<WorktreeFolderText> {
    InUse {
        setting: WorktreeFolderText,
        value: application.settings().general.worktree_folder.clone(),
    }
}

pub(super) fn worktree_folder_row(
    entity: &Entity<TypedField<WorktreeFolderText>>,
    resetting: &Resetting<'_>,
) -> AnyElement {
    let row = TypedRow {
        setting: SettingName::WorktreeFolder,
        label: LABEL,
        explanation: EXPLANATION.into(),
        refusal: |folder: &WorktreeFolder| {
            format!(
                "Not saved. Type a folder such as {}. The folder in use is still {folder}.",
                WorktreeFolder::default()
            )
        },
    };
    row.drawn_below_its_label(entity, resetting)
}
