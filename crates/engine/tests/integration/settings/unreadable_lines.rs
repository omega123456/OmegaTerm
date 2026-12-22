use omegaterm_engine::contract::settings::{SettingChange, ThemeName};
use omegaterm_engine::settings::unreadable_lines::ReadableText;
use omegaterm_engine::settings::writing::{SettingsStep, text_after};
use proptest::prelude::{ProptestConfig, Strategy, prop_assert_eq, prop_oneof, proptest};

use super::support::{read, read_after};

const PIECES: [&str; 16] = [
    "theme = \"Nord\"",
    "theme = Nord",
    "blur = true",
    "blur == true",
    "[mouse]",
    "[mouse",
    "[[mouse]]",
    "values = [1,",
    "2]",
    "text = \"\"\"",
    "text = \"open",
    "= 5",
    "# a note",
    "",
    "accent = \"#7dcfff",
    "a.b = { c = 1",
];

fn broken_file() -> impl Strategy<Value = String> {
    let known_piece = (0..PIECES.len()).prop_map(|position| String::from(PIECES[position]));
    let line = prop_oneof![4 => known_piece, 1 => "[ -~]{0,20}"];
    proptest::collection::vec(line, 0..12).prop_map(|lines| lines.join("\n"))
}

#[test]
fn each_broken_line_is_named_with_its_number() {
    let text = ReadableText::of("blur = true\nnot a line\n\n[mouse\n").unwrap();
    let unreadable: Vec<(usize, &str)> = text
        .unreadable_lines()
        .iter()
        .map(|unreadable| (unreadable.line, unreadable.text.as_str()))
        .collect();

    assert_eq!(unreadable, [(2, "not a line"), (4, "[mouse")]);
}

#[test]
fn a_value_that_never_ends_costs_only_its_own_line() {
    let text = ReadableText::of("list = [1, 2\nblur = false\n").unwrap();

    assert_eq!(text.document().get("blur").unwrap().as_bool(), Some(false));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]
    #[test]
    fn any_broken_file_is_read_and_written_back_unchanged(original in broken_file()) {
        if let Some(text) = ReadableText::of(&original) {
            let written = text.with_original_lines(&text.document().clone().into_mut().to_string());
            prop_assert_eq!(written, original);
        }
    }

    #[test]
    fn a_setting_can_be_changed_in_any_broken_file(original in broken_file()) {
        if let Some(text) = ReadableText::of(&original) {
            let before = read(&original).settings;
            let after = before.clone().with_change(SettingChange::Theme(ThemeName::Paper));
            let step = SettingsStep { before: &before, after: &after };
            let written = text_after(&step, &text);
            prop_assert_eq!(read_after(&written, &after).settings, after);
        }
    }
}
