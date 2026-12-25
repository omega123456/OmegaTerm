use gpui::{AnyElement, Entity};
use omegaterm_engine::contract::settings::{NumberLimits, SettingChange, SettingName};

use crate::application::state::Application;
use crate::settings_panel::resetting::Resetting;
use crate::settings_panel::seconds_field::{SecondsSetting, seconds_row};
use crate::settings_panel::typed_field::{InUse, TypedField};

#[derive(Clone, PartialEq)]
pub(super) struct TimeFrom;

impl SecondsSetting for TimeFrom {
    const NAME: SettingName = SettingName::PromptTimeFrom;
    const LABEL: &'static str = "Times from, in seconds";
    const SELECTOR: &'static str = "prompt-time-from";
    const LIMITS: NumberLimits = NumberLimits::PROMPT_TIME_FROM_SECONDS;

    fn change_to(seconds: u16) -> SettingChange {
        SettingChange::PromptTimeFrom(seconds)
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
    let most = TimeFrom::LIMITS.maximum;
    let explanation = format!("Up to {most}. With 0, every command shows its time.");
    seconds_row(entity, explanation, resetting)
}
