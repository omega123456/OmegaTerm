use std::ops::Range;

use toml_edit::{Array, Document, DocumentMut, Item, Table, TableLike, Value};

use crate::contract::settings::Settings;

use super::entries::{Entry, EntryEdit, EntryPlace, Section, edits_between};
use super::unreadable_lines::ReadableText;

const LINE_END: char = '\n';
const COMMENT_START: char = '#';

pub struct SettingsStep<'settings> {
    pub before: &'settings Settings,
    pub after: &'settings Settings,
}

pub fn text_of(settings: &Settings) -> String {
    let mut document = DocumentMut::new();
    for entry in super::entries::entries_of(settings) {
        set_entry(&mut document, &entry);
    }
    document.to_string()
}

pub fn text_after(step: &SettingsStep<'_>, file: &ReadableText) -> String {
    let edits = edits_between(step.before, step.after);
    let edited = with_new_values(file.document().clone().into_mut(), &edits);
    let edited = without_removed_entries(edited, &edits);
    file.with_original_lines(&edited)
}

fn with_new_values(mut document: DocumentMut, edits: &[EntryEdit]) -> String {
    for edit in edits {
        let EntryEdit::Set(entry) = edit else {
            continue;
        };
        set_entry(&mut document, entry);
    }
    document.to_string()
}

fn set_entry(document: &mut DocumentMut, entry: &Entry) {
    let Some(section) = writable_section(document, entry.place.section) else {
        return;
    };
    let mut value = entry.value.clone();
    let Some(current) = section.get_mut(&entry.place.name) else {
        section.insert(&entry.place.name, Item::Value(value));
        return;
    };
    if let Some(current_value) = current.as_value() {
        keep_layout_of_list(&mut value, current_value);
        *value.decor_mut() = current_value.decor().clone();
    }
    *current = Item::Value(value);
}

fn keep_layout_of_list(value: &mut Value, current: &Value) {
    let lists = value.as_array_mut().zip(current.as_array());
    if let Some((list, current_list)) = lists {
        *list = with_layout_of(list, current_list);
    }
}

fn with_layout_of(list: &Array, current_list: &Array) -> Array {
    let mut laid_out = list.clone();
    for (entry, current_entry) in laid_out.iter_mut().zip(current_list) {
        *entry.decor_mut() = current_entry.decor().clone();
    }
    laid_out.set_trailing(current_list.trailing().clone());
    laid_out.set_trailing_comma(current_list.trailing_comma());
    laid_out
}

fn writable_section(document: &mut DocumentMut, section: Section) -> Option<&mut dyn TableLike> {
    let mut table: &mut dyn TableLike = document.as_table_mut();
    for name in section.path() {
        let item = table.entry(name).or_insert_with(new_section);
        if !item.is_table_like() {
            *item = new_section();
        }
        table = item.as_table_like_mut()?;
    }
    Some(table)
}

fn new_section() -> Item {
    let mut table = Table::new();
    table.set_implicit(true);
    Item::Table(table)
}

fn without_removed_entries(text: String, edits: &[EntryEdit]) -> String {
    edits
        .iter()
        .filter_map(|edit| match edit {
            EntryEdit::Remove(place) => Some(place),
            EntryEdit::Set(_) => None,
        })
        .fold(text, |text, place| {
            without_entry(&text, place).unwrap_or(text)
        })
}

fn without_entry(text: &str, place: &EntryPlace) -> Option<String> {
    let document = Document::parse(text.to_owned()).ok()?;
    let section = readable_section(&document, place.section)?;
    if section.is_inline_table() {
        return without_inline_entry(document.into_mut(), place);
    }
    let entry = section.as_table_like()?.get_key_value(&place.name)?;
    let whole_entry = entry.0.span()?.start..entry.1.span()?.end;
    Some(without_entry_text(text, whole_entry))
}

fn readable_section(document: &Document<String>, section: Section) -> Option<&Item> {
    section
        .path()
        .iter()
        .try_fold(document.as_item(), |item, name| item.get(*name))
}

fn without_inline_entry(mut document: DocumentMut, place: &EntryPlace) -> Option<String> {
    writable_section(&mut document, place.section)?.remove(&place.name);
    Some(document.to_string())
}

fn without_entry_text(text: &str, entry: Range<usize>) -> String {
    let line_start = text[..entry.start]
        .rfind(LINE_END)
        .map_or(0, |line_end| line_end + 1);
    let after_entry = &text[entry.end..];
    let line_rest_length = after_entry.find(LINE_END).unwrap_or(after_entry.len());
    let (line_rest, following) = after_entry.split_at(line_rest_length);
    let before = &text[..line_start];
    let comment = line_rest.trim_start();
    if comment.starts_with(COMMENT_START) {
        return format!("{before}{comment}{following}");
    }
    let following = following.strip_prefix(LINE_END).unwrap_or(following);
    format!("{before}{following}")
}
