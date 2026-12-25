use toml_edit::Item;

use crate::contract::colour_roles::ColourRole;
use crate::contract::colours::Colour;
use crate::contract::prompt::{PromptColour, PromptPart};
use crate::contract::shells::Platform;
use crate::contract::shortcuts::{KeyCombination, ShortcutAction};

use super::entries::Section;

const COLOUR_EXAMPLE: &str = "#7dcfff";

pub trait ChangeKind {
    type Name: Copy + Ord;
    type Change: Clone;

    const WORD: &'static str;

    fn section(&self) -> Section;
    fn known_names(&self) -> Vec<&'static str>;
    fn find_name(&self, name: &str) -> Option<Self::Name>;
    fn read(&self, item: &Item) -> Option<Self::Change>;
    fn example(&self, name: Self::Name) -> String;
}

pub struct ColourChangeKind;

impl ChangeKind for ColourChangeKind {
    type Name = ColourRole;
    type Change = Colour;

    const WORD: &'static str = "colour";

    fn section(&self) -> Section {
        Section::Colours
    }

    fn known_names(&self) -> Vec<&'static str> {
        ColourRole::ALL.iter().map(|role| role.name()).collect()
    }

    fn find_name(&self, name: &str) -> Option<ColourRole> {
        ColourRole::from_name(name)
    }

    fn read(&self, item: &Item) -> Option<Colour> {
        item.as_str()?.parse().ok()
    }

    fn example(&self, _role: ColourRole) -> String {
        format!("a colour like \"{COLOUR_EXAMPLE}\"")
    }
}

pub struct PromptColourKind;

impl ChangeKind for PromptColourKind {
    type Name = PromptPart;
    type Change = PromptColour;

    const WORD: &'static str = "part of the prompt";

    fn section(&self) -> Section {
        Section::PromptColours
    }

    fn known_names(&self) -> Vec<&'static str> {
        PromptPart::ALL.iter().map(|part| part.name()).collect()
    }

    fn find_name(&self, name: &str) -> Option<PromptPart> {
        PromptPart::from_name(name)
    }

    fn read(&self, item: &Item) -> Option<PromptColour> {
        PromptColour::from_name(item.as_str()?)
    }

    fn example(&self, _part: PromptPart) -> String {
        let names: Vec<&str> = PromptColour::ALL
            .iter()
            .map(|colour| colour.name())
            .collect();
        format!("one of {}", names.join(", "))
    }
}

pub struct ShortcutChangeKind {
    pub platform: Platform,
}

impl ChangeKind for ShortcutChangeKind {
    type Name = ShortcutAction;
    type Change = Option<KeyCombination>;

    const WORD: &'static str = "shortcut";

    fn section(&self) -> Section {
        Section::Shortcuts(self.platform)
    }

    fn known_names(&self) -> Vec<&'static str> {
        ShortcutAction::ALL
            .iter()
            .map(|action| action.name())
            .collect()
    }

    fn find_name(&self, name: &str) -> Option<ShortcutAction> {
        ShortcutAction::from_name(name)
    }

    fn read(&self, item: &Item) -> Option<Option<KeyCombination>> {
        let text = item.as_str()?;
        if text.is_empty() {
            return Some(None);
        }
        KeyCombination::read(text, self.platform)
            .filter(|keys| keys.can_be_shortcut())
            .map(Some)
    }

    fn example(&self, action: ShortcutAction) -> String {
        let example = match action.default_keys_text(self.platform) {
            "" => ShortcutAction::SplitRight.default_keys_text(self.platform),
            keys => keys,
        };
        format!("keys like \"{example}\"")
    }
}
