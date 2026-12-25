use gpui::{AnyElement, Entity};
use omegaterm_engine::contract::settings::{NumberLimits, SettingChange, SettingName};

use crate::application::settings_view::PanelChange;
use crate::application::state::Application;
use crate::settings_panel::resetting::Resetting;
use crate::settings_panel::typed_field::{InUse, TypedField, TypedFieldLook, TypedSetting};
use crate::settings_panel::typed_row::TypedRow;

const LABEL: &str = "Times from, in seconds";
const FIELD_WIDTH: f32 = 68.0;

#[derive(Clone, PartialEq)]
pub(super) struct TimeFrom;

impl TypedSetting for TimeFrom {
    type Value = u16;

    fn look(&self) -> TypedFieldLook {
        TypedFieldLook {
            label: LABEL.into(),
            selector: "prompt-time-from".into(),
            width: FIELD_WIDTH,
        }
    }

    fn text_of(&self, seconds: u16) -> String {
        seconds.to_string()
    }

    fn read(&self, typed: &str) -> Option<u16> {
        let seconds: u16 = typed.parse().ok()?;
        let is_allowed = NumberLimits::PROMPT_TIME_FROM_SECONDS.allows(seconds.into());
        is_allowed.then_some(seconds)
    }

    fn change_to(&self, seconds: u16, _application: &Application) -> PanelChange {
        PanelChange::Setting(SettingChange::PromptTimeFrom(seconds))
    }
}

pub(super) fn time_from_in_use(application: &Application) -> InUse<TimeFrom> {
    InUse {
        setting: TimeFrom,
        value: application.settings().prompt.time_from_seconds,
    }
}

pub(super) fn time_from_row(
    entity: &Entity<TypedField<TimeFrom>>,
    resetting: &Resetting<'_>,
) -> AnyElement {
    let most = NumberLimits::PROMPT_TIME_FROM_SECONDS.maximum;
    let row = TypedRow {
        setting: SettingName::PromptTimeFrom,
        label: LABEL,
        explanation: format!("Up to {most}. With 0, every command shows its time."),
        refusal: |seconds: &u16| {
            let most = NumberLimits::PROMPT_TIME_FROM_SECONDS.maximum;
            format!(
                "Not saved. Type a whole number from 0 to {most}. The number is still {seconds}."
            )
        },
    };
    row.drawn(entity, resetting)
}
