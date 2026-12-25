use std::collections::BTreeMap;

use enum_map::enum_map;
use serde::Serialize;
use serde::de::DeserializeOwned;
use toml_edit::{DocumentMut, Item, Key, Table, TableLike, Value};

use crate::contract::problems::SettingsProblem;
use crate::contract::prompt::PromptSettings;
use crate::contract::settings::Settings;
use crate::contract::shells::Platform;
use crate::contract::shortcuts::{KeyCombination, ShortcutAction};

use super::accepted_values::AcceptedValues;
use super::change_kinds::{ChangeKind, ColourChangeKind, PromptColourKind, ShortcutChangeKind};
use super::entries::{Section, is_section, table_of};
use super::nearest_name::unknown_name_message;
use super::shortcuts::{SharedKeys, Shortcuts};
use super::unreadable_lines::{ReadableText, UnreadableLine, is_stand_in};

const SHORTCUTS: &str = "shortcuts";
const PROMPT: &str = "prompt";
const COLOURS: &str = "colors";
const SECTION_NAMES: [&str; 7] = [
    "general", "terminal", "mouse", "alerts", PROMPT, SHORTCUTS, COLOURS,
];

#[derive(Clone, Debug, PartialEq)]
pub struct ReadSettings {
    pub settings: Settings,
    pub problems: Vec<SettingsProblem>,
}

pub fn read_settings(file: &ReadableText, last_working: &Settings) -> ReadSettings {
    let mut reader = SettingsReader {
        file,
        last_working,
        has_unreadable_section: false,
        problems: Vec::new(),
    };
    reader.report_unreadable_lines();
    reader.check_sections();
    reader.check_shortcut_sections();
    reader.check_prompt_sections();
    let settings = reader.settings();
    reader.report_shared_keys(&settings);
    ReadSettings {
        settings,
        problems: reader.problems_in_line_order(),
    }
}

struct SettingsReader<'file> {
    file: &'file ReadableText,
    last_working: &'file Settings,
    has_unreadable_section: bool,
    problems: Vec<SettingsProblem>,
}

struct FileEntry<'file> {
    name: &'file str,
    item: &'file Item,
    line: Option<usize>,
}

struct NamedEntry<'entry, Name> {
    name: Name,
    entry: &'entry FileEntry<'entry>,
}

impl<'file> SettingsReader<'file> {
    fn settings(&mut self) -> Settings {
        let last_working = self.last_working;
        Settings {
            look: self.plain_section(Section::Look, &last_working.look),
            general: self.plain_section(Section::General, &last_working.general),
            terminal: self.plain_section(Section::Terminal, &last_working.terminal),
            mouse: self.plain_section(Section::Mouse, &last_working.mouse),
            alerts: self.plain_section(Section::Alerts, &last_working.alerts),
            prompt: self.prompt(),
            shortcuts: enum_map! { platform => self.shortcuts(platform) },
            colors: self.changes_in(&ColourChangeKind, &last_working.colors),
        }
    }

    fn prompt(&mut self) -> PromptSettings {
        let last_prompt = &self.last_working.prompt;
        let mut colors = self.changes_in(&PromptColourKind, &last_prompt.colors);
        colors.retain(|part, colour| colour.role() != part.own_role());
        PromptSettings {
            colors,
            ..self.plain_section(Section::Prompt, last_prompt)
        }
    }

    fn plain_section<Values>(&mut self, section: Section, last_values: &Values) -> Values
    where
        Values: Clone + Default + DeserializeOwned + Serialize,
    {
        let Some(entries) = self.entries_in(section) else {
            return self.values_of_missing_section(last_values);
        };
        let last_table = table_of(last_values);
        let mut table = table_of(&Values::default());
        for entry in entries {
            let value = self.plain_value(&entry, &last_table);
            table.extend(value.map(|value| (entry.name, value)));
        }
        toml_edit::de::from_document(DocumentMut::from(table))
            .unwrap_or_else(|_| last_values.clone())
    }

    fn plain_value(&mut self, entry: &FileEntry<'_>, last_table: &Table) -> Option<Value> {
        let Some(last_value) = last_table.get(entry.name).and_then(Item::as_value) else {
            let known_names: Vec<&str> = last_table.iter().map(|(name, _)| name).collect();
            let message = unknown_name_message("setting", entry.name, &known_names);
            self.report(entry.line, message);
            return None;
        };
        let accepted_values = AcceptedValues::of_setting(entry.name);
        let accepted = accepted_values.accept(entry.item);
        if accepted.is_some() {
            return accepted;
        }
        let reason = refusal_reason(entry, &accepted_values);
        if let Some(nearest) = accepted_values.nearest(entry.item) {
            let used = shown_value(&nearest);
            self.report(entry.line, format!("{reason} The nearest is used: {used}."));
            return Some(nearest);
        }
        let kept = shown_value(last_value);
        self.report(entry.line, format!("{reason} It stays {kept}."));
        Some(last_value.clone())
    }

    fn shortcuts(
        &mut self,
        platform: Platform,
    ) -> BTreeMap<ShortcutAction, Option<KeyCombination>> {
        let last_changes = &self.last_working.shortcuts[platform];
        let mut changes = self.changes_in(&ShortcutChangeKind { platform }, last_changes);
        changes.retain(|action, keys| *keys != action.default_keys(platform));
        changes
    }

    fn changes_in<Kind: ChangeKind>(
        &mut self,
        kind: &Kind,
        last_changes: &BTreeMap<Kind::Name, Kind::Change>,
    ) -> BTreeMap<Kind::Name, Kind::Change> {
        let Some(entries) = self.entries_in(kind.section()) else {
            return self.values_of_missing_section(last_changes);
        };
        let named_entries: Vec<_> = entries
            .iter()
            .filter_map(|entry| self.named_entry(kind, entry))
            .collect();
        let mut changes = BTreeMap::new();
        for named in &named_entries {
            let change = self
                .change_in(kind, named)
                .or_else(|| last_changes.get(&named.name).cloned());
            changes.extend(change.map(|change| (named.name, change)));
        }
        changes
    }

    fn named_entry<'entry, Kind: ChangeKind>(
        &mut self,
        kind: &Kind,
        entry: &'entry FileEntry<'entry>,
    ) -> Option<NamedEntry<'entry, Kind::Name>> {
        let name = kind.find_name(entry.name);
        if name.is_none() {
            let message = unknown_name_message(Kind::WORD, entry.name, &kind.known_names());
            self.report(entry.line, message);
        }
        name.map(|name| NamedEntry { name, entry })
    }

    fn change_in<Kind: ChangeKind>(
        &mut self,
        kind: &Kind,
        named: &NamedEntry<'_, Kind::Name>,
    ) -> Option<Kind::Change> {
        let entry = named.entry;
        let change = kind.read(entry.item);
        if change.is_none() {
            let example = kind.example(named.name);
            self.report(entry.line, needed_change(entry, &example));
        }
        change
    }

    fn values_of_missing_section<Values: Clone + Default>(&self, last_values: &Values) -> Values {
        if self.has_unreadable_section {
            return last_values.clone();
        }
        Values::default()
    }

    fn entries_in(&self, section: Section) -> Option<Vec<FileEntry<'file>>> {
        let table = self.table_at(section.path())?;
        let entries = self.entries_of(table);
        let belongs_to_section = match section {
            Section::Look => is_top_level_setting,
            Section::Prompt => is_prompt_setting,
            _ => |_: &FileEntry<'_>| true,
        };
        Some(entries.into_iter().filter(belongs_to_section).collect())
    }

    fn table_at(&self, path: &[&str]) -> Option<&'file dyn TableLike> {
        path.iter()
            .try_fold(self.file.document().as_item(), |item, name| item.get(*name))?
            .as_table_like()
    }

    fn entries_of(&self, table: &'file dyn TableLike) -> Vec<FileEntry<'file>> {
        table
            .iter()
            .map(|(name, item)| FileEntry {
                name,
                item,
                line: table.key(name).and_then(|key| self.line_of(key)),
            })
            .collect()
    }

    fn line_of(&self, key: &Key) -> Option<usize> {
        let start = key.span()?.start;
        let text_before = self.file.document().raw().get(..start)?;
        Some(text_before.matches('\n').count() + 1)
    }

    fn check_sections(&mut self) {
        for entry in self.entries_of(self.file.document().as_table()) {
            self.check_section(&entry);
        }
    }

    fn check_section(&mut self, entry: &FileEntry<'_>) {
        let is_known = SECTION_NAMES.contains(&entry.name);
        if is_known && !entry.item.is_table_like() {
            self.report_section(entry, section_written_as_value(entry.name, entry.name));
        }
        if !is_known && is_section(entry.item) {
            let message = unknown_name_message("section", entry.name, &SECTION_NAMES);
            self.report_section(entry, message);
        }
    }

    fn check_shortcut_sections(&mut self) {
        let Some(shortcuts) = self.table_at(&[SHORTCUTS]) else {
            return;
        };
        let entries = self.entries_of(shortcuts);
        for entry in entries.iter().filter(|entry| !is_shortcut_section(entry)) {
            self.report_section(entry, misplaced_shortcut(entry.name));
        }
    }

    fn check_prompt_sections(&mut self) {
        let Some(prompt) = self.table_at(&[PROMPT]) else {
            return;
        };
        for entry in self.entries_of(prompt) {
            self.check_prompt_section(&entry);
        }
    }

    fn check_prompt_section(&mut self, entry: &FileEntry<'_>) {
        let is_known = entry.name == COLOURS;
        if is_known && !entry.item.is_table_like() {
            let message = section_written_as_value(COLOURS, &format!("{PROMPT}.{COLOURS}"));
            self.report_section(entry, message);
        }
        if !is_known && is_section(entry.item) {
            let message = unknown_name_message("section", entry.name, &[COLOURS]);
            self.report_section(entry, message);
        }
    }

    fn report_section(&mut self, entry: &FileEntry<'_>, message: String) {
        self.has_unreadable_section = true;
        if !is_stand_in(entry.name) {
            self.report(entry.line, message);
        }
    }

    fn report_unreadable_lines(&mut self) {
        for unreadable in self.file.unreadable_lines() {
            self.report(Some(unreadable.line), unreadable_line_reason(unreadable));
        }
    }

    fn report_shared_keys(&mut self, settings: &Settings) {
        for platform in Platform::ALL {
            self.report_shared_keys_on(*platform, settings);
        }
    }

    fn report_shared_keys_on(&mut self, platform: Platform, settings: &Settings) {
        let section = Section::Shortcuts(platform);
        let entries = self.entries_in(section).unwrap_or_default();
        for shared in Shortcuts::on(platform, settings).shared_keys() {
            let line = line_of_action(&entries, shared.second)
                .or_else(|| line_of_action(&entries, shared.first));
            self.report(line, shared_keys_message(shared, platform));
        }
    }

    fn report(&mut self, line: Option<usize>, message: String) {
        self.problems.push(SettingsProblem { line, message });
    }

    fn problems_in_line_order(mut self) -> Vec<SettingsProblem> {
        self.problems
            .sort_by_key(|problem| problem.line.unwrap_or(usize::MAX));
        self.problems
    }
}

fn is_top_level_setting(entry: &FileEntry<'_>) -> bool {
    !SECTION_NAMES.contains(&entry.name) && !is_section(entry.item)
}

fn is_prompt_setting(entry: &FileEntry<'_>) -> bool {
    entry.name != COLOURS && !is_section(entry.item)
}

fn is_shortcut_section(entry: &FileEntry<'_>) -> bool {
    Platform::from_name(entry.name).is_some() && entry.item.is_table_like()
}

fn line_of_action(entries: &[FileEntry<'_>], action: ShortcutAction) -> Option<usize> {
    entries
        .iter()
        .find(|entry| entry.name == action.name())?
        .line
}

fn refusal_reason(entry: &FileEntry<'_>, accepted_values: &AcceptedValues) -> String {
    let name = entry.name;
    if entry.item.as_str().is_some_and(is_stand_in) {
        return format!("The value of \"{name}\" can't be read. Put text in quotes.");
    }
    format!("\"{name}\" can be {}.", accepted_values.description())
}

fn shown_value(value: &Value) -> String {
    if let Some(number) = value.as_float() {
        return number.to_string();
    }
    value.to_string().trim().into()
}

fn needed_change(entry: &FileEntry<'_>, example: &str) -> String {
    format!(
        "\"{}\" needs {example}. It keeps its last value.",
        entry.name
    )
}

fn section_written_as_value(name: &str, whole_name: &str) -> String {
    format!("\"{name}\" is a section. Write it as [{whole_name}].")
}

fn misplaced_shortcut(name: &str) -> String {
    format!("\"{name}\" belongs under [shortcuts.mac] or [shortcuts.windows].")
}

fn shared_keys_message(shared: SharedKeys, platform: Platform) -> String {
    format!(
        "\"{}\" and \"{}\" share {}.",
        shared.first.label(),
        shared.second.label(),
        shared.keys.text(platform)
    )
}

fn unreadable_line_reason(unreadable: &UnreadableLine) -> String {
    let text = &unreadable.text;
    let is_section_line = text.starts_with('[');
    let name = text.split('=').next().unwrap_or_default().trim();
    match (is_section_line, unreadable.is_repeated) {
        (true, true) => format!("{text} is already above. Put its settings there."),
        (true, false) => format!("\"{text}\" isn't a section. Write it as [name]."),
        (false, true) => format!("\"{name}\" is already set above."),
        (false, false) => format!("\"{text}\" isn't a setting. Write it as name = value."),
    }
}
