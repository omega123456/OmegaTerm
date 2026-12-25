use omegaterm_engine::contract::stored_layouts::StoredLayoutId;
use omegaterm_engine::workspace::stored::free_layout_id;

fn file_name(name: &str) -> String {
    free_layout_id(name, []).to_string()
}

#[test]
fn a_file_name_keeps_only_letters_digits_and_dashes() {
    assert_eq!(file_name("Morning review"), "morning-review");
    assert_eq!(file_name("  a/b\\c: \"d\" ..  "), "a-b-c-d");
    assert_eq!(file_name("../../settings"), "settings");
    assert_eq!(file_name("Release 1.4"), "release-1-4");
}

#[test]
fn a_name_without_usable_letters_still_gets_a_file() {
    assert_eq!(file_name("🚀"), "layout");
    assert_eq!(file_name("朝"), "layout");
}

#[test]
fn a_very_long_name_is_cut() {
    let name = file_name(&"word ".repeat(100));

    assert!(name.len() <= 60);
    assert!(!name.ends_with('-'));
}

#[test]
fn names_that_windows_keeps_for_itself_are_avoided() {
    assert_eq!(file_name("CON"), "layout-con");
    assert_eq!(file_name("com1"), "layout-com1");
    assert_eq!(file_name("Lpt9"), "layout-lpt9");
    assert_eq!(file_name("console"), "console");
    assert_eq!(file_name("com"), "com");
    assert_eq!(file_name("com12"), "com12");
}

#[test]
fn a_taken_name_gets_a_number() {
    let taken = ["Review", "review-2"].map(StoredLayoutId::from_file_name);

    assert_eq!(free_layout_id("review", &taken).as_str(), "review-3");
}
