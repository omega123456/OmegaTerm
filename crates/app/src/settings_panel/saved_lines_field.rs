use gpui::{
    AnyElement, Entity, InteractiveElement as _, IntoElement as _, ParentElement as _, Styled as _,
    div,
};
use gpui_component::ElementExt as _;
use omegaterm_engine::contract::settings::{SettingChange, SettingName, TerminalSettings};

use crate::app_zoom::sized;
use crate::application::settings_view::PanelChange;
use crate::application::state::Application;

use super::controls::{Explanation, explanation};
use super::resetting::{Resetting, SettingTitle};
use super::setting_texts::with_separators;
use super::typed_field::{InUse, TypedField, TypedFieldLook, TypedSetting};

const LABEL: &str = "Lines each pane keeps";
const FIELD_BOTTOM: f32 = 8.0;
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
    let field = entity.read(resetting.cx);
    let is_refused = field.is_refused();
    let text = match is_refused {
        true => refusal(field.in_use().value),
        false => description(),
    };
    let explained = Explanation {
        id: "saved-lines-explanation".into(),
        text: text.into(),
        is_refusal: is_refused,
    };
    let field_and_explanation = div()
        .debug_selector(|| "saved-lines-row".into())
        .on_prepaint(field.notes_place())
        .child(div().mb(sized(FIELD_BOTTOM)).child(entity.clone()))
        .child(explanation(explained, resetting.colours()));
    let title = SettingTitle::label(SettingName::ScrollbackLines, LABEL);
    div()
        .child(resetting.title(title))
        .child(field_and_explanation)
        .into_any_element()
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
