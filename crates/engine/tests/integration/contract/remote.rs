use omegaterm_engine::contract::remote::{ServerName, ShownFolder};

#[test]
fn a_server_is_shown_by_the_name_it_was_given() {
    assert_eq!(ServerName::new("web1").to_string(), "web1");
    assert_eq!(
        ServerName::new("bücher.example").to_string(),
        "bücher.example"
    );
}

#[test]
fn a_folder_elsewhere_is_shown_as_the_finished_text() {
    assert_eq!(ShownFolder::new("~/a b").to_string(), "~/a b");
}

#[test]
fn names_from_elsewhere_never_carry_control_characters() {
    assert_eq!(ServerName::new("we\x1b[31mb\n1").to_string(), "we[31mb1");
    assert_eq!(ShownFolder::new("~/a\u{9b}pi\x07").to_string(), "~/api");
}
