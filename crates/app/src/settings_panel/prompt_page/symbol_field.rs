use gpui::{AnyElement, Entity};
use omegaterm_engine::contract::prompt::PromptSymbol;
use omegaterm_engine::contract::settings::{SettingChange, SettingName};

use crate::application::settings_view::PanelChange;
use crate::application::state::Application;
use crate::settings_panel::resetting::Resetting;
use crate::settings_panel::typed_field::{InUse, TypedField, TypedFieldLook, TypedSetting};
use crate::settings_panel::typed_row::TypedRow;

const LABEL: &str = "Symbol where you type";
const FIELD_WIDTH: f32 = 68.0;

#[derive(Clone, PartialEq)]
pub(super) struct SymbolText;

impl TypedSetting for SymbolText {
    type Value = PromptSymbol;

    fn look(&self) -> TypedFieldLook {
        TypedFieldLook {
            label: LABEL.into(),
            selector: "prompt-symbol".into(),
            width: FIELD_WIDTH,
        }
    }

    fn text_of(&self, symbol: PromptSymbol) -> String {
        symbol.to_string()
    }

    fn read(&self, typed: &str) -> Option<PromptSymbol> {
        PromptSymbol::try_from(typed.to_owned()).ok()
    }

    fn change_to(&self, symbol: PromptSymbol, _application: &Application) -> PanelChange {
        PanelChange::Setting(SettingChange::PromptSymbol(symbol))
    }
}

pub(super) fn symbol_in_use(application: &Application) -> InUse<SymbolText> {
    InUse {
        setting: SymbolText,
        value: application.settings().prompt.symbol.clone(),
    }
}

pub(super) fn symbol_row(
    entity: &Entity<TypedField<SymbolText>>,
    resetting: &Resetting<'_>,
) -> AnyElement {
    let most = PromptSymbol::MOST_CHARACTERS;
    let row = TypedRow {
        setting: SettingName::PromptSymbol,
        label: LABEL,
        explanation: format!("Up to {most} characters, or empty. root always gets #."),
        refusal: |symbol: &PromptSymbol| {
            let most = PromptSymbol::MOST_CHARACTERS;
            format!("Not saved. Type up to {most} characters. The symbol is still {symbol}.")
        },
    };
    row.drawn(entity, resetting)
}
