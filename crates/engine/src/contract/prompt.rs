use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::colour_roles::ColourRole;

const DEFAULT_SYMBOL: &str = "❯";
const DEFAULT_TIME_FROM_SECONDS: u16 = 3;

named_choices! {
    pub enum PromptPart {
        Username => "username",
        Folder => "folder",
        Branch => "branch",
        Changes => "changes",
        Exit => "exit",
        Time => "time",
        Clock => "clock",
    }
}

impl PromptPart {
    pub const fn own_role(self) -> ColourRole {
        match self {
            Self::Username | Self::Time | Self::Clock => ColourRole::QuietText,
            Self::Folder => ColourRole::FishColorCwd,
            Self::Branch => ColourRole::Magenta,
            Self::Changes => ColourRole::Yellow,
            Self::Exit => ColourRole::FishColorStatus,
        }
    }
}

named_choices! {
    #[derive(Default)]
    pub enum PromptLines {
        #[default]
        Two => "two",
        One => "one",
    }
}

named_choices! {
    #[derive(Default)]
    pub enum FolderStyle {
        #[default]
        WhenNeeded => "when_needed",
        Always => "always",
        Name => "name",
    }
}

named_choices! {
    pub enum PromptColour {
        Foreground => "foreground",
        QuietText => "quiet_text",
        Red => "red",
        Yellow => "yellow",
        Green => "green",
        Cyan => "cyan",
        Blue => "blue",
        Magenta => "magenta",
    }
}

impl PromptColour {
    pub const fn role(self) -> ColourRole {
        match self {
            Self::Foreground => ColourRole::Foreground,
            Self::QuietText => ColourRole::QuietText,
            Self::Red => ColourRole::Red,
            Self::Yellow => ColourRole::Yellow,
            Self::Green => ColourRole::Green,
            Self::Cyan => ColourRole::Cyan,
            Self::Blue => ColourRole::Blue,
            Self::Magenta => ColourRole::Magenta,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(from = "Vec<PromptPart>", into = "Vec<PromptPart>")]
pub struct PromptOrder(Vec<PromptPart>);

impl PromptOrder {
    pub fn parts(&self) -> &[PromptPart] {
        &self.0
    }

    pub fn with_part_at(&self, moved: PromptPart, place: usize) -> Self {
        let mut parts = self.0.clone();
        parts.retain(|part| *part != moved);
        parts.insert(place.min(parts.len()), moved);
        Self(parts)
    }

    pub fn place_of(&self, wanted: PromptPart) -> usize {
        let place = self.0.iter().position(|part| *part == wanted);
        place.unwrap_or_default()
    }

    fn append_once(&mut self, part: PromptPart) {
        if !self.0.contains(&part) {
            self.0.push(part);
        }
    }

    fn complete_with(&mut self, part: PromptPart) {
        if !self.0.contains(&part) {
            self.put_at_its_default_place(part);
        }
    }

    fn put_at_its_default_place(&mut self, missing: PromptPart) {
        let parts_before = self.0.iter().filter(|part| **part < missing);
        let nearest_before = parts_before.max().copied();
        let place = nearest_before.map_or(0, |part| self.place_of(part) + 1);
        self.0.insert(place, missing);
    }
}

impl Default for PromptOrder {
    fn default() -> Self {
        Self(PromptPart::ALL.to_vec())
    }
}

impl From<Vec<PromptPart>> for PromptOrder {
    fn from(parts: Vec<PromptPart>) -> Self {
        let mut order = Self(Vec::new());
        for part in parts {
            order.append_once(part);
        }
        for part in PromptPart::ALL {
            order.complete_with(*part);
        }
        order
    }
}

impl From<PromptOrder> for Vec<PromptPart> {
    fn from(order: PromptOrder) -> Self {
        order.0
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(into = "String", try_from = "String")]
pub struct PromptSymbol(String);

#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[error(
    "a symbol has at most {} characters and no control characters",
    PromptSymbol::MOST_CHARACTERS
)]
pub struct UnusableSymbol;

impl PromptSymbol {
    pub const MOST_CHARACTERS: usize = 3;

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for PromptSymbol {
    fn default() -> Self {
        Self(DEFAULT_SYMBOL.into())
    }
}

impl TryFrom<String> for PromptSymbol {
    type Error = UnusableSymbol;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let is_short = text.chars().count() <= Self::MOST_CHARACTERS;
        let is_usable = is_short && !text.chars().any(char::is_control);
        is_usable.then_some(Self(text)).ok_or(UnusableSymbol)
    }
}

impl From<PromptSymbol> for String {
    fn from(symbol: PromptSymbol) -> Self {
        symbol.0
    }
}

impl fmt::Display for PromptSymbol {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

pub type PromptColours = BTreeMap<PromptPart, PromptColour>;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct PromptSettings {
    pub parts: PromptOrder,
    pub hidden: BTreeSet<PromptPart>,
    pub lines: PromptLines,
    pub symbol: PromptSymbol,
    pub empty_line: bool,
    pub folder: FolderStyle,
    pub time_from_seconds: u16,
    #[serde(skip)]
    pub colors: PromptColours,
}

impl PromptSettings {
    pub fn shows(&self, part: PromptPart) -> bool {
        !self.hidden.contains(&part)
    }

    pub fn role_of(&self, part: PromptPart) -> ColourRole {
        self.colors
            .get(&part)
            .map_or_else(|| part.own_role(), |colour| colour.role())
    }
}

impl Default for PromptSettings {
    fn default() -> Self {
        Self {
            parts: PromptOrder::default(),
            hidden: BTreeSet::from([PromptPart::Clock]),
            lines: PromptLines::default(),
            symbol: PromptSymbol::default(),
            empty_line: false,
            folder: FolderStyle::default(),
            time_from_seconds: DEFAULT_TIME_FROM_SECONDS,
            colors: PromptColours::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PromptPartShown {
    pub part: PromptPart,
    pub is_shown: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PromptPartColour {
    pub part: PromptPart,
    pub colour: Option<PromptColour>,
}
