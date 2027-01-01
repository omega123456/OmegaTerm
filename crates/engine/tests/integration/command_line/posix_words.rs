use std::collections::BTreeSet;
use std::path::Path;

use omegaterm_engine::command_line::completions::posix_words::PosixWord;
use omegaterm_engine::command_line::completions::remote_files::{
    from_files, from_names, start_of_path,
};
use omegaterm_engine::command_line::completions::{FoundCompletions, TypedText};

const HOME: &str = "/home/me";

fn word(before_cursor: &str) -> PosixWord {
    PosixWord::before_cursor(before_cursor)
}

fn path_of(before_cursor: &str) -> String {
    start_of_path(before_cursor, Path::new(HOME))
}

fn texts(found: &FoundCompletions) -> Vec<&str> {
    found.items.iter().map(|item| item.text.as_str()).collect()
}

fn written_for(before_cursor: &str, file: &str) -> String {
    let found = from_files(before_cursor, vec![file.into()]);
    let kept: String = before_cursor.chars().take(found.start).collect();
    format!("{kept}{}", found.items[0].text)
}

#[test]
fn the_word_before_the_cursor_is_read_without_its_quotes() {
    assert_eq!(word("cat some").text, "some");
    assert_eq!(word(r"cat some\ fi").text, "some fi");
    assert_eq!(word("cat 'some fi").text, "some fi");
    assert_eq!(word(r#"cat "it's \"so\" \x"#).text, r#"it's "so" \x"#);
    assert_eq!(word(r"cat 'a\'b").text, r"a\b");
    assert_eq!(word("cat 'some folder'/fi").text, "some folder/fi");
    assert_eq!(word("cat <input").text, "input");
    assert_eq!(word("cat ").text, "");
    assert_eq!(word("echo é ü").typed_length, 1);
}

#[test]
fn the_first_word_of_every_command_is_a_command() {
    let commands = [
        "",
        "gre",
        "  gre",
        "ls | gre",
        "ls;gre",
        "ls && gre",
        "x=$(gre",
        "a\ngre",
        "sudo gre",
        "if true; then gre",
        "! gre",
    ];
    for line in commands {
        assert!(word(line).is_command, "{line:?}");
    }
    for line in ["ls gre", "ls > gre", "ls | grep fi", "echo sudo gre", "ls "] {
        assert!(!word(line).is_command, "{line:?}");
    }
}

#[test]
fn only_an_open_tilde_stands_for_the_home_folder() {
    assert_eq!(path_of("cat ~/ap"), "/home/me/ap");
    assert_eq!(path_of("cat '~/ap"), "~/ap");
    assert_eq!(path_of("cat ~other/ap"), "~other/ap");
    assert_eq!(path_of("cat ap"), "ap");
}

#[test]
fn chosen_files_are_written_in_the_quotes_that_were_typed() {
    assert_eq!(written_for("cat so", "some file"), r"cat some\ file");
    assert_eq!(written_for("cat ~/so", "some file"), r"cat ~/some\ file");
    assert_eq!(written_for("cat '", "it's"), r"cat 'it'\''s'");
    assert_eq!(written_for("cat \"", "a$b`c"), r#"cat "a\$b\`c""#);
    assert_eq!(written_for("cat \"", "go!"), r#"cat "go"'!'"""#);
    assert_eq!(written_for("cat ", "~odd&(x)"), r"cat \~odd\&\(x\)");
    assert_eq!(written_for("cat ", "日本 é"), r"cat 日本\ é");
}

#[test]
fn an_open_quote_stays_open_behind_a_folder() {
    assert_eq!(written_for("cd 'so", "some folder/"), "cd 'some folder/");
    assert_eq!(
        written_for("cd 'some folder/in", "inner/"),
        "cd 'some folder/inner/"
    );
    assert_eq!(written_for("cd so", "some folder/"), r"cd some\ folder/");
}

#[test]
fn files_keep_the_folder_that_was_typed() {
    let files = ["file.txt", "folder/", "bad\nname"].map(Into::into);
    let found = from_files("cat ~/a/f", files.into());
    assert_eq!(texts(&found), ["~/a/file.txt", "~/a/folder/"]);
    let typed = TypedText {
        text: "cat ~/a/f".into(),
        cursor: 9,
    };
    assert_eq!(found.start + found.length, typed.cursor);
}

#[test]
fn files_and_names_are_found_in_any_letter_case() {
    let files = ["DOCK/", "Documents/", "docs/"].map(Into::into);
    let found = from_files("cd do", files.into());
    assert_eq!(texts(&found), ["DOCK/", "Documents/", "docs/"]);
    let names: BTreeSet<String> = ["GET", "getconf"].map(Into::into).into();
    let found = from_names("get", &names).unwrap();
    assert_eq!(texts(&found), ["GET", "getconf"]);
}

#[test]
fn typed_capital_letters_prefer_the_same_letter_case() {
    let found_for = |line: &str| from_files(line, ["Documents/", "docs/"].map(Into::into).into());
    assert_eq!(texts(&found_for("cd Doc")), ["Documents/"]);
    assert_eq!(texts(&found_for("cd DOC")), ["Documents/", "docs/"]);
}

#[test]
fn names_are_offered_only_where_a_command_begins() {
    let names: BTreeSet<String> = ["grep", "greet", "ls"].map(Into::into).into();
    let found = from_names("ls | gre", &names).unwrap();
    assert_eq!(texts(&found), ["greet", "grep"]);
    assert_eq!((found.start, found.length), (5, 3));
    for line in ["ls gre", "./gre", "", "nothing"] {
        assert_eq!(from_names(line, &names), None, "{line:?}");
    }
}
