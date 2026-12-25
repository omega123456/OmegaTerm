use gpui::{
    AnyElement, Entity, InteractiveElement as _, IntoElement as _, ParentElement as _,
    SharedString, Styled as _, div,
};
use gpui_component::ElementExt as _;
use omegaterm_engine::contract::settings::SettingName;

use crate::app_zoom::sized;

use super::controls::{Explanation, explanation};
use super::resetting::Resetting;
use super::typed_field::{TypedField, TypedSetting};

const GAP: f32 = 8.0;

pub(super) struct TypedRow<Value> {
    pub setting: SettingName,
    pub label: &'static str,
    pub explanation: String,
    pub refusal: fn(&Value) -> String,
}

impl<Value> TypedRow<Value> {
    pub fn drawn<Setting: TypedSetting<Value = Value>>(
        self,
        entity: &Entity<TypedField<Setting>>,
        resetting: &Resetting<'_>,
    ) -> AnyElement {
        let field = entity.read(resetting.cx);
        let is_refusal = field.is_refused();
        let text = match is_refusal {
            true => (self.refusal)(&field.in_use().value),
            false => self.explanation,
        };
        let explained = Explanation {
            id: SharedString::from(format!("{}-explanation", self.setting)).into(),
            text: text.into(),
            is_refusal,
        };
        let label_and_field = div()
            .flex()
            .items_center()
            .gap(sized(GAP))
            .child(div().flex_1().min_w_0().child(self.label))
            .child(entity.clone());
        let selector = format!("{}-row", self.setting);
        div()
            .debug_selector(move || selector)
            .on_prepaint(field.notes_place())
            .child(resetting.beside(self.setting, label_and_field))
            .child(explanation(explained, resetting.colours()))
            .into_any_element()
    }
}
