use std::path::{Path, PathBuf};

use omegaterm_engine::command_line::prompt::{PromptFacts, short_folder_elsewhere};
use omegaterm_engine::contract::activity::ExitStatus;

fn facts() -> PromptFacts {
    PromptFacts {
        folder: PathBuf::from("/home/me/code"),
        home: PathBuf::from("/home/me"),
        ..PromptFacts::default()
    }
}

fn plain(prompt: &str) -> String {
    let colours = regex::Regex::new("\x1b\\[[0-9;]*m").unwrap();
    colours.replace_all(prompt, "").into_owned()
}

#[test]
fn the_prompt_has_folder_branch_and_failure() {
    let full = PromptFacts {
        branch: Some("main".into()),
        last_status: Some(ExitStatus(127)),
        ..facts()
    };
    let folder = PathBuf::from("~").join("code");
    let expected = format!("{} main ✘ 127\n", folder.display());
    assert_eq!(plain(&full.text()), expected);
}

#[test]
fn success_and_the_home_folder_are_short() {
    let at_home = PromptFacts {
        folder: "/home/me".into(),
        last_status: Some(ExitStatus::SUCCESS),
        ..facts()
    };
    assert_eq!(plain(&at_home.text()), "~\n");
}

#[test]
fn control_characters_in_a_folder_name_are_left_out() {
    let odd = PromptFacts {
        folder: "/tmp/a\x1b[31mb".into(),
        ..facts()
    };
    assert_eq!(plain(&odd.text()), "/tmp/a[31mb\n");
}

#[test]
fn the_shells_own_prompt_wins() {
    let own = PromptFacts {
        shell_prompt: "\x01\x1b[31m\x02me> ".into(),
        ..facts()
    };
    assert_eq!(own.text(), "\x1b[31mme> ");
}

#[test]
fn a_folder_elsewhere_is_shortened_with_its_own_home_and_slashes() {
    let home = Path::new("/home/me");
    let short = |folder: &str| short_folder_elsewhere(Path::new(folder), home);
    assert_eq!(short("/home/me"), "~");
    assert_eq!(short("/home/me/api/src"), "~/api/src");
    assert_eq!(short(r"\home\me\api"), "~/api");
    assert_eq!(short("/home/melanie"), "/home/melanie");
    assert_eq!(short("/"), "/");
    let without_home = short_folder_elsewhere(Path::new("/srv"), Path::new(""));
    assert_eq!(without_home, "/srv");
}

#[test]
fn the_prompt_of_a_shell_elsewhere_uses_its_short_folder() {
    let elsewhere = PromptFacts {
        folder: "/home/me/api".into(),
        branch: Some("main".into()),
        is_elsewhere: true,
        ..facts()
    };
    assert_eq!(plain(&elsewhere.text()), "~/api main\n");
}
