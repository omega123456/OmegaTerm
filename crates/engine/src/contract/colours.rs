use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use enum_map::EnumMap;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::colour_roles::ColourRole;
use super::tokyo_night::TOKYO_NIGHT;

const COLOUR_PREFIX: char = '#';
const HEX_DIGIT_COUNT: usize = 6;
const SHORT_HEX_DIGIT_COUNT: usize = 3;
const HEX_BASE: u32 = 16;

pub type ColourChanges = BTreeMap<ColourRole, Colour>;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(into = "String", try_from = "String")]
pub struct Colour {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

impl Colour {
    pub const fn from_hex(hex: u32) -> Self {
        let [_, red, green, blue] = hex.to_be_bytes();
        Self { red, green, blue }
    }

    pub const fn to_hex(self) -> u32 {
        u32::from_be_bytes([0, self.red, self.green, self.blue])
    }

    pub fn from_typed_text(text: &str) -> Option<Self> {
        let text = text.trim();
        let digits = text.strip_prefix(COLOUR_PREFIX).unwrap_or(text);
        let all_digits = with_short_form_doubled(digits);
        format!("{COLOUR_PREFIX}{all_digits}").parse().ok()
    }
}

fn with_short_form_doubled(digits: &str) -> String {
    if digits.chars().count() != SHORT_HEX_DIGIT_COUNT {
        return digits.into();
    }
    digits.chars().flat_map(|digit| [digit, digit]).collect()
}

#[derive(Clone, Debug, Eq, Error, PartialEq)]
#[error("\"{0}\" is not a colour like \"#7dcfff\"")]
pub struct UnreadableColour(pub String);

impl FromStr for Colour {
    type Err = UnreadableColour;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        text.strip_prefix(COLOUR_PREFIX)
            .filter(|digits| is_six_hex_digits(digits))
            .and_then(|digits| u32::from_str_radix(digits, HEX_BASE).ok())
            .map(Self::from_hex)
            .ok_or_else(|| UnreadableColour(text.into()))
    }
}

fn is_six_hex_digits(digits: &str) -> bool {
    let has_right_length = digits.len() == HEX_DIGIT_COUNT;
    has_right_length && digits.chars().all(|digit| digit.is_ascii_hexdigit())
}

impl TryFrom<String> for Colour {
    type Error = UnreadableColour;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl fmt::Display for Colour {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{COLOUR_PREFIX}{:06x}", self.to_hex())
    }
}

impl From<Colour> for String {
    fn from(colour: Colour) -> Self {
        colour.to_string()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ColourPalette(EnumMap<ColourRole, Colour>);

impl ColourPalette {
    pub const fn new(colours: EnumMap<ColourRole, Colour>) -> Self {
        Self(colours)
    }

    pub fn colour(&self, role: ColourRole) -> Colour {
        self.0[role]
    }

    pub fn with_changes(mut self, changes: &ColourChanges) -> Self {
        self.0
            .extend(changes.iter().map(|(role, colour)| (*role, *colour)));
        self
    }
}

impl Default for ColourPalette {
    fn default() -> Self {
        TOKYO_NIGHT.clone()
    }
}
