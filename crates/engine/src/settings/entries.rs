use serde::Serialize;
use toml_edit::{DocumentMut, Item, Table, Value};

use crate::contract::settings::Settings;
use crate::contract::shells::Platform;
use crate::contract::shortcuts::ShortcutChanges;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Section {
    Look,
    General,
    Terminal,
    Mouse,
    Alerts,
    Prompt,
    PromptColours,
    Shortcuts(Platform),
    Colours,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EntryPlace {
    pub section: Section,
    pub name: String,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub place: EntryPlace,
    pub value: Value,
}

#[derive(Clone, Debug)]
pub enum EntryEdit {
    Set(Entry),
    Remove(EntryPlace),
}

impl Section {
    pub const fn path(self) -> &'static [&'static str] {
        match self {
            Self::Look => &[],
            Self::General => &["general"],
            Self::Terminal => &["terminal"],
            Self::Mouse => &["mouse"],
            Self::Alerts => &["alerts"],
            Self::Prompt => &["prompt"],
            Self::PromptColours => &["prompt", "colors"],
            Self::Shortcuts(Platform::Mac) => &["shortcuts", "mac"],
            Self::Shortcuts(Platform::Windows) => &["shortcuts", "windows"],
            Self::Colours => &["colors"],
        }
    }

    fn entry(self, name: &str, value: Value) -> Entry {
        Entry {
            place: EntryPlace {
                section: self,
                name: name.into(),
            },
            value,
        }
    }

    fn entries(self, values: &impl Serialize) -> Vec<Entry> {
        table_of(values)
            .into_iter()
            .filter_map(|(name, item)| Some(self.entry(&name, item.into_value().ok()?)))
            .collect()
    }
}

pub fn table_of(values: &impl Serialize) -> Table {
    toml_edit::ser::to_document(values)
        .map(DocumentMut::into_table)
        .unwrap_or_default()
}

pub fn entries_of(settings: &Settings) -> Vec<Entry> {
    [
        Section::Look.entries(&settings.look),
        Section::General.entries(&settings.general),
        Section::Terminal.entries(&settings.terminal),
        Section::Mouse.entries(&settings.mouse),
        Section::Alerts.entries(&settings.alerts),
        Section::Prompt.entries(&settings.prompt),
        prompt_colour_entries(settings),
        shortcut_entries(&settings.shortcuts, Platform::Mac),
        shortcut_entries(&settings.shortcuts, Platform::Windows),
        colour_entries(settings),
    ]
    .concat()
}

fn shortcut_entries(changes: &ShortcutChanges, platform: Platform) -> Vec<Entry> {
    changes[platform]
        .iter()
        .map(|(action, keys)| {
            let text = keys.map_or_else(String::new, |keys| keys.text(platform));
            Section::Shortcuts(platform).entry(action.name(), text.into())
        })
        .collect()
}

fn prompt_colour_entries(settings: &Settings) -> Vec<Entry> {
    settings
        .prompt
        .colors
        .iter()
        .map(|(part, colour)| Section::PromptColours.entry(part.name(), colour.name().into()))
        .collect()
}

fn colour_entries(settings: &Settings) -> Vec<Entry> {
    settings
        .colors
        .iter()
        .map(|(role, colour)| Section::Colours.entry(role.name(), colour.to_string().into()))
        .collect()
}

pub fn edits_between(before: &Settings, after: &Settings) -> Vec<EntryEdit> {
    let entries_before = entries_of(before);
    let entries_after = entries_of(after);
    let removals = entries_before
        .iter()
        .filter(|entry| value_at(&entries_after, &entry.place).is_none())
        .map(|entry| EntryEdit::Remove(entry.place.clone()));
    let new_values = entries_after
        .iter()
        .filter(|entry| value_at(&entries_before, &entry.place) != Some(entry.value.to_string()))
        .map(|entry| EntryEdit::Set(entry.clone()));
    removals.chain(new_values).collect()
}

fn value_at(entries: &[Entry], place: &EntryPlace) -> Option<String> {
    entries
        .iter()
        .find(|entry| entry.place == *place)
        .map(|entry| entry.value.to_string())
}

pub fn is_section(item: &Item) -> bool {
    item.is_table_like() || item.is_array_of_tables()
}
