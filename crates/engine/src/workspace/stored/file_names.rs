use jiff::civil::DateTime;

use crate::contract::stored_layouts::StoredLayoutId;

const LONGEST_NAME: usize = 60;
const SEPARATOR: char = '-';
const NAME_WITHOUT_LETTERS: &str = "layout";
const MOMENT_FORMAT: &str = "%Y-%m-%dT%H-%M-%S";
const DAY_FORMAT: &str = "%Y-%m-%d";
const NAMES_WINDOWS_KEEPS_FOR_ITSELF: [&str; 4] = ["aux", "con", "nul", "prn"];
const NUMBERED_NAMES_WINDOWS_KEEPS_FOR_ITSELF: [&str; 2] = ["com", "lpt"];

pub fn free_layout_id<'id>(
    name: &str,
    taken: impl IntoIterator<Item = &'id StoredLayoutId>,
) -> StoredLayoutId {
    let taken: Vec<&StoredLayoutId> = taken.into_iter().collect();
    free_id(&usable_file_name(name), &taken)
}

pub(super) fn id_of_day(taken: DateTime) -> StoredLayoutId {
    StoredLayoutId::from_file_name(taken.strftime(DAY_FORMAT).to_string())
}

pub(super) fn id_of_moment(taken: DateTime, others: &[&StoredLayoutId]) -> StoredLayoutId {
    free_id(&taken.strftime(MOMENT_FORMAT).to_string(), others)
}

fn free_id(wanted: &str, taken: &[&StoredLayoutId]) -> StoredLayoutId {
    let is_free = |candidate: &StoredLayoutId| {
        !taken
            .iter()
            .any(|id| id.as_str().eq_ignore_ascii_case(candidate.as_str()))
    };
    let numbered = (2_u32..).map(|number| format!("{wanted}{SEPARATOR}{number}"));
    std::iter::once(wanted.to_owned())
        .chain(numbered)
        .map(StoredLayoutId::from_file_name)
        .find(is_free)
        .unwrap_or_else(|| StoredLayoutId::from_file_name(wanted))
}

fn usable_file_name(name: &str) -> String {
    let words: Vec<String> = name
        .split(|letter: char| !letter.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    let joined: String = words
        .join(&SEPARATOR.to_string())
        .chars()
        .take(LONGEST_NAME)
        .collect();
    let file_name = joined.trim_end_matches(SEPARATOR);
    if file_name.is_empty() {
        return NAME_WITHOUT_LETTERS.into();
    }
    if belongs_to_windows(file_name) {
        return format!("{NAME_WITHOUT_LETTERS}{SEPARATOR}{file_name}");
    }
    file_name.into()
}

fn belongs_to_windows(file_name: &str) -> bool {
    let is_numbered = NUMBERED_NAMES_WINDOWS_KEEPS_FOR_ITSELF
        .iter()
        .filter_map(|device| file_name.strip_prefix(device))
        .any(is_one_digit);
    is_numbered || NAMES_WINDOWS_KEEPS_FOR_ITSELF.contains(&file_name)
}

fn is_one_digit(text: &str) -> bool {
    text.len() == 1 && text.starts_with(|digit: char| digit.is_ascii_digit())
}
