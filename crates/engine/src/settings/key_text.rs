use crate::contract::input::{Key, Modifiers, NamedKey};
use crate::contract::shells::Platform;
use crate::contract::shortcuts::KeyCombination;

const SEPARATOR: &str = "+";
const PLUS_KEY_AFTER_SEPARATOR: &str = "++";
const FUNCTION_KEY_PREFIX: char = 'F';
const HIGHEST_FUNCTION_KEY: u8 = 24;

struct ModifierNames {
    command: &'static str,
    control: &'static str,
    alt: &'static str,
    shift: &'static str,
}

const MAC_MODIFIERS: ModifierNames = ModifierNames {
    command: "Cmd",
    control: "Ctrl",
    alt: "Option",
    shift: "Shift",
};

const WINDOWS_MODIFIERS: ModifierNames = ModifierNames {
    command: "Win",
    control: "Ctrl",
    alt: "Alt",
    shift: "Shift",
};

struct KeyTextParts<'text> {
    modifiers: &'text str,
    key: &'text str,
}

impl KeyCombination {
    pub fn new(modifiers: Modifiers, key: Key) -> Self {
        Self {
            modifiers,
            key: key.as_printed(),
        }
    }

    pub fn read(text: &str, platform: Platform) -> Option<Self> {
        let parts = split_key_from_modifiers(text.trim());
        let modifiers = ModifierNames::on(platform).read(parts.modifiers)?;
        let key = Key::read(parts.key)?;
        Some(Self::new(modifiers, key))
    }

    pub fn text(self, platform: Platform) -> String {
        let mut names = ModifierNames::on(platform).held_in(self.modifiers);
        names.push(self.key.text());
        names.join(SEPARATOR)
    }

    pub const fn can_be_shortcut(self) -> bool {
        let Modifiers {
            control,
            alt,
            command,
            ..
        } = self.modifiers;
        let has_strong_modifier = control || alt || command;
        has_strong_modifier || matches!(self.key, Key::Function(_))
    }
}

impl ModifierNames {
    const fn on(platform: Platform) -> Self {
        match platform {
            Platform::Mac => MAC_MODIFIERS,
            Platform::Windows => WINDOWS_MODIFIERS,
        }
    }

    fn read(&self, text: &str) -> Option<Modifiers> {
        let held: Vec<&str> = text
            .split(SEPARATOR)
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .collect();
        let known = [self.command, self.control, self.alt, self.shift];
        let has_only_known_modifiers = held.iter().all(|name| known.contains(name));
        has_only_known_modifiers.then(|| Modifiers {
            control: held.contains(&self.control),
            alt: held.contains(&self.alt),
            shift: held.contains(&self.shift),
            command: held.contains(&self.command),
        })
    }

    fn held_in(&self, modifiers: Modifiers) -> Vec<String> {
        [
            modifiers.command.then_some(self.command),
            modifiers.control.then_some(self.control),
            modifiers.alt.then_some(self.alt),
            modifiers.shift.then_some(self.shift),
        ]
        .into_iter()
        .flatten()
        .map(String::from)
        .collect()
    }
}

fn split_key_from_modifiers(text: &str) -> KeyTextParts<'_> {
    if let Some(modifiers) = text.strip_suffix(PLUS_KEY_AFTER_SEPARATOR) {
        return KeyTextParts {
            modifiers,
            key: SEPARATOR,
        };
    }
    let Some((modifiers, key)) = text.rsplit_once(SEPARATOR) else {
        return KeyTextParts {
            modifiers: "",
            key: text,
        };
    };
    KeyTextParts {
        modifiers,
        key: key.trim(),
    }
}

impl Key {
    fn read(text: &str) -> Option<Self> {
        NamedKey::from_name(text)
            .map(Self::Named)
            .or_else(|| read_character(text))
            .or_else(|| read_function_key(text))
    }

    fn text(self) -> String {
        match self {
            Self::Character(character) => character.to_string(),
            Self::Named(name) => name.to_string(),
            Self::Function(number) => format!("{FUNCTION_KEY_PREFIX}{number}"),
        }
    }

    fn as_printed(self) -> Self {
        match self {
            Self::Character(' ') => Self::Named(NamedKey::Space),
            Self::Character(character) => Self::Character(capital_letter(character)),
            Self::Named(_) | Self::Function(_) => self,
        }
    }
}

fn capital_letter(character: char) -> char {
    let mut capitals = character.to_uppercase();
    let is_single_letter = capitals.len() == 1;
    capitals
        .next()
        .filter(|_| is_single_letter)
        .unwrap_or(character)
}

fn read_character(text: &str) -> Option<Key> {
    let mut characters = text.chars();
    let character = characters.next()?;
    let is_single = characters.next().is_none();
    let is_printed = !character.is_control() && !character.is_whitespace();
    (is_single && is_printed).then_some(Key::Character(character))
}

fn read_function_key(text: &str) -> Option<Key> {
    let number = text.strip_prefix(FUNCTION_KEY_PREFIX)?.parse().ok()?;
    let exists = (1..=HIGHEST_FUNCTION_KEY).contains(&number);
    exists.then_some(Key::Function(number))
}
