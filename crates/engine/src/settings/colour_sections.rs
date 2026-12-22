use crate::contract::colour_roles::ColourRole;
use crate::contract::colours::{Colour, ColourPalette};

use super::contrast::{READABLE_RATIO, contrast_ratio, nearest_readable};

const LIST_PREFIX: &str = "fish_pager_color_";
const FISH_PREFIX: &str = "fish_color_";
const LIST_LABEL_PREFIX: &str = "list ";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ColourSection {
    Fish,
    Terminal,
    TabBar,
}

const COMMON_FISH_ROLES: [ColourRole; 10] = [
    ColourRole::FishColorCommand,
    ColourRole::FishColorParam,
    ColourRole::FishColorOption,
    ColourRole::FishColorQuote,
    ColourRole::FishColorError,
    ColourRole::FishColorAutosuggestion,
    ColourRole::FishColorValidPath,
    ColourRole::FishColorOperator,
    ColourRole::FishColorComment,
    ColourRole::FishColorCwd,
];

const COMMON_TERMINAL_ROLES: [ColourRole; 4] = [
    ColourRole::Background,
    ColourRole::Foreground,
    ColourRole::Cursor,
    ColourRole::Selection,
];

const TAB_BAR_ROLES: [ColourRole; 7] = [
    ColourRole::TabBar,
    ColourRole::QuietText,
    ColourRole::Accent,
    ColourRole::AgentWorking,
    ColourRole::AgentNeedsYou,
    ColourRole::AgentDone,
    ColourRole::AgentFailed,
];

impl ColourSection {
    pub const ALL: [Self; 3] = [Self::Fish, Self::Terminal, Self::TabBar];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Fish => "Fish",
            Self::Terminal => "Terminal",
            Self::TabBar => "Tab bar",
        }
    }

    pub const fn common_roles(self) -> &'static [ColourRole] {
        match self {
            Self::Fish => &COMMON_FISH_ROLES,
            Self::Terminal => &COMMON_TERMINAL_ROLES,
            Self::TabBar => &TAB_BAR_ROLES,
        }
    }

    pub fn all_roles(self) -> Vec<ColourRole> {
        ColourRole::ALL
            .iter()
            .copied()
            .filter(|role| role.section() == self)
            .collect()
    }
}

impl ColourRole {
    pub fn section(self) -> ColourSection {
        if TAB_BAR_ROLES.contains(&self) {
            return ColourSection::TabBar;
        }
        if self.name().starts_with("fish_") {
            return ColourSection::Fish;
        }
        ColourSection::Terminal
    }

    pub fn belongs_to_whole_window(self) -> bool {
        self.section() == ColourSection::TabBar
    }

    pub const fn is_background(self) -> bool {
        matches!(
            self,
            Self::Background
                | Self::Selection
                | Self::TabBar
                | Self::FishColorSelection
                | Self::FishColorSearchMatch
                | Self::FishPagerColorBackground
                | Self::FishPagerColorSecondaryBackground
                | Self::FishPagerColorSelectedBackground
        )
    }

    pub fn compared_role(self) -> Self {
        if self.is_background() {
            return Self::Foreground;
        }
        if self.belongs_to_whole_window() {
            return Self::TabBar;
        }
        if self.is_on_selected_completion() {
            return Self::FishPagerColorSelectedBackground;
        }
        Self::Background
    }

    const fn is_on_selected_completion(self) -> bool {
        matches!(
            self,
            Self::FishPagerColorSelectedCompletion
                | Self::FishPagerColorSelectedDescription
                | Self::FishPagerColorSelectedPrefix
        )
    }

    pub fn label(self) -> String {
        let plain_name = self
            .name()
            .replace(LIST_PREFIX, LIST_LABEL_PREFIX)
            .replace(FISH_PREFIX, "")
            .replace('_', " ");
        with_capital_letter(&plain_name)
    }
}

fn with_capital_letter(text: &str) -> String {
    let mut letters = text.chars();
    letters
        .next()
        .into_iter()
        .flat_map(char::to_uppercase)
        .chain(letters)
        .collect()
}

impl ColourPalette {
    pub fn contrast_of(&self, role: ColourRole) -> f64 {
        contrast_ratio(self.colour(role), self.colour(role.compared_role()))
    }

    pub fn is_readable(&self, role: ColourRole) -> bool {
        self.contrast_of(role) >= READABLE_RATIO
    }

    pub fn readable_colour_for(&self, role: ColourRole) -> Colour {
        nearest_readable(self.colour(role), self.colour(role.compared_role()))
    }
}
