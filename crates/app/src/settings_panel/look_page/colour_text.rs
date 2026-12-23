use omegaterm_engine::contract::colours::Colour;

use crate::application::settings_view::PanelChange;
use crate::application::state::Application;
use crate::settings_panel::controls::Explanation;
use crate::settings_panel::typed_field::{InUse, TypedField, TypedFieldLook, TypedSetting};

use super::colour_place::ColourPlace;

const WIDTH_OF_SIX_DIGITS: f32 = 84.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum TextPlace {
    Row,
    Picker,
}

#[derive(Clone, PartialEq)]
pub(super) struct ColourText {
    pub colour: ColourPlace,
    pub shown_in: TextPlace,
}

impl ColourText {
    fn selector(&self) -> String {
        let role = self.colour.role;
        match self.shown_in {
            TextPlace::Row => format!("hex-{role}"),
            TextPlace::Picker => "picker-hex".into(),
        }
    }
}

impl TypedSetting for ColourText {
    type Value = Colour;

    fn look(&self) -> TypedFieldLook {
        let label = self.colour.role.label();
        TypedFieldLook {
            label: format!("{label} hex value").into(),
            selector: self.selector().into(),
            width: WIDTH_OF_SIX_DIGITS,
        }
    }

    fn text_of(&self, colour: Colour) -> String {
        colour.to_string()
    }

    fn read(&self, typed: &str) -> Option<Colour> {
        Colour::from_typed_text(typed)
    }

    fn change_to(&self, colour: Colour, application: &Application) -> PanelChange {
        PanelChange::Colour(self.colour.change_to(colour, application))
    }
}

pub(super) fn colour_text_in_use(
    colour: ColourPlace,
    application: &Application,
) -> InUse<ColourText> {
    InUse {
        setting: ColourText {
            colour,
            shown_in: TextPlace::Row,
        },
        value: colour.colour_in_use(application),
    }
}

pub(super) fn refusal_of(field: &TypedField<ColourText>) -> Option<Explanation> {
    let in_use = field.in_use();
    let text = format!(
        "Not a colour. Type six digits like #c0caf5, or three like #abc. The colour is still {}.",
        in_use.value
    );
    field.is_refused().then(|| Explanation {
        id: format!("refused-{}", in_use.setting.selector()).into(),
        text: text.into(),
        is_refusal: true,
    })
}
