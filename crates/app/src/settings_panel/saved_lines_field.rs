use gpui::{AnyElement, Entity};
use omegaterm_engine::contract::settings::{SettingChange, SettingName, TerminalSettings};

use crate::application::settings_view::PanelChange;
use crate::application::state::Application;

use super::resetting::Resetting;
use super::setting_texts::with_separators;
use super::typed_field::{InUse, TypedField, TypedFieldLook, TypedSetting};
use super::typed_row::TypedRow;

const LABEL: &str = "Lines each pane keeps";
const FIELD_WIDTH: f32 = 96.0;

#[derive(Clone, PartialEq)]
pub(super) struct SavedLines;

impl TypedSetting for SavedLines {
    type Value = usize;

    fn look(&self) -> TypedFieldLook {
        TypedFieldLook {
            label: LABEL.into(),
            selector: "saved-lines".into(),
            width: FIELD_WIDTH,
        }
    }

    fn text_of(&self, lines: usize) -> String {
        lines.to_string()
    }

    fn read(&self, typed: &str) -> Option<usize> {
        let lines = typed.parse().ok()?;
        let is_offered = TerminalSettings::OFFERED_SCROLLBACK_LINES.contains(&lines);
        is_offered.then_some(lines)
    }

    fn change_to(&self, lines: usize, _application: &Application) -> PanelChange {
        PanelChange::Setting(SettingChange::ScrollbackLines(lines))
    }
}

pub(super) fn saved_lines_in_use(application: &Application) -> InUse<SavedLines> {
    InUse {
        setting: SavedLines,
        value: application.settings().terminal.scrollback_lines,
    }
}

pub(super) fn saved_lines_row(
    entity: &Entity<TypedField<SavedLines>>,
    resetting: &Resetting<'_>,
) -> AnyElement {
    let row = TypedRow {
        setting: SettingName::ScrollbackLines,
        label: LABEL,
        explanation: description(),
        refusal: |lines: &usize| refusal(*lines),
    };
    row.drawn_below_its_label(entity, resetting)
}

fn description() -> String {
    let offered = offered_numbers();
    format!(
        "A whole number {offered}. With a smaller number, every pane loses its older lines at once."
    )
}

fn refusal(lines_in_use: usize) -> String {
    let offered = offered_numbers();
    let in_use = with_separators(lines_in_use);
    format!(
        "Not saved. Type a whole number {offered}, digits only. The number in use is still {in_use}."
    )
}

fn offered_numbers() -> String {
    let offered = TerminalSettings::OFFERED_SCROLLBACK_LINES;
    let fewest = with_separators(*offered.start());
    let most = with_separators(*offered.end());
    format!("from {fewest} to {most}")
}
