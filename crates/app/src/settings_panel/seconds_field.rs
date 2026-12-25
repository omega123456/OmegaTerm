use gpui::{AnyElement, Entity};
use omegaterm_engine::contract::settings::{NumberLimits, SettingChange, SettingName};

use crate::application::settings_view::PanelChange;
use crate::application::state::Application;

use super::resetting::Resetting;
use super::typed_field::{TypedField, TypedFieldLook, TypedSetting};
use super::typed_row::TypedRow;

const FIELD_WIDTH: f32 = 68.0;

pub(super) trait SecondsSetting: Clone + PartialEq + 'static {
    const NAME: SettingName;
    const LABEL: &'static str;
    const SELECTOR: &'static str;
    const LIMITS: NumberLimits;

    fn change_to(seconds: u16) -> SettingChange;
}

impl<Setting: SecondsSetting> TypedSetting for Setting {
    type Value = u16;

    fn look(&self) -> TypedFieldLook {
        TypedFieldLook {
            label: Self::LABEL.into(),
            selector: Self::SELECTOR.into(),
            width: FIELD_WIDTH,
        }
    }

    fn text_of(&self, seconds: u16) -> String {
        seconds.to_string()
    }

    fn read(&self, typed: &str) -> Option<u16> {
        let seconds: u16 = typed.parse().ok()?;
        Self::LIMITS.allows(seconds.into()).then_some(seconds)
    }

    fn change_to(&self, seconds: u16, _application: &Application) -> PanelChange {
        PanelChange::Setting(<Self as SecondsSetting>::change_to(seconds))
    }
}

pub(super) fn seconds_row<Setting: SecondsSetting>(
    entity: &Entity<TypedField<Setting>>,
    explanation: String,
    resetting: &Resetting<'_>,
) -> AnyElement {
    let row = TypedRow {
        setting: Setting::NAME,
        label: Setting::LABEL,
        explanation,
        refusal: |seconds: &u16| refusal(Setting::LIMITS, *seconds),
    };
    row.drawn(entity, resetting)
}

fn refusal(limits: NumberLimits, seconds: u16) -> String {
    let NumberLimits {
        minimum, maximum, ..
    } = limits;
    format!(
        "Not saved. Type a whole number from {minimum} to {maximum}. The number is still {seconds}."
    )
}
