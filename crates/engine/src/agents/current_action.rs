use std::ops::RangeInclusive;

const SPINNER_RANGES: [RangeInclusive<char>; 4] = [
    '\u{2800}'..='\u{28FF}',
    '\u{25D0}'..='\u{25D3}',
    '\u{2720}'..='\u{2749}',
    '\u{25DC}'..='\u{25E1}',
];
const OTHER_SPINNERS: [char; 4] = ['*', '·', '•', '∗'];

pub(super) fn from_title(title: &str) -> Option<String> {
    let words: Vec<&str> = title
        .split_whitespace()
        .filter(|word| !is_spinner(word))
        .collect();
    (!words.is_empty()).then(|| words.join(" "))
}

fn is_spinner(word: &str) -> bool {
    let mut characters = word.chars();
    let is_single_character = characters.next().is_some_and(is_spinner_character);
    is_single_character && characters.next().is_none()
}

fn is_spinner_character(character: char) -> bool {
    OTHER_SPINNERS.contains(&character)
        || SPINNER_RANGES
            .iter()
            .any(|range| range.contains(&character))
}
