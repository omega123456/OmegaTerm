use std::path::{Path, PathBuf};

use omegaterm_engine::command_line::prompt::{PromptFacts, PromptServer, short_folder_elsewhere};
use omegaterm_engine::contract::activity::ExitStatus;
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::remote::ServerName;
use omegaterm_engine::terminal::styled_text::StyledText;

const RESET: &str = "\x1b[0m";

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

fn on_server(user: &str, account_here: &str) -> PromptFacts {
    PromptFacts {
        server: Some(PromptServer {
            name: ServerName::new("web1"),
            user: user.into(),
            account_here: account_here.into(),
        }),
        folder: "/home/me/api".into(),
        branch: Some("main".into()),
        last_status: Some(ExitStatus(2)),
        is_elsewhere: true,
        ..facts()
    }
}

#[test]
fn the_server_comes_first_in_its_own_colour() {
    let prompt = on_server("me", "me").text();
    assert_eq!(plain(&prompt), "web1 ~/api main ✘ 2\n");
    let mut server = StyledText::default();
    server.add_coloured("web1", ColourRole::FishColorHost);
    let server = server.finish().replace(RESET, "");
    assert!(prompt.starts_with(&server), "{prompt:?}");
}

#[test]
fn another_user_and_the_administrator_are_named() {
    let text = |user: &str, account: &str| plain(&on_server(user, account).text());
    assert_eq!(text("deploy", "me"), "deploy@web1 ~/api main ✘ 2\n");
    assert_eq!(text("root", "root"), "root@web1 ~/api main ✘ 2\n");
    assert_eq!(text("me", ""), "me@web1 ~/api main ✘ 2\n");
    assert_eq!(text("me", "Me"), "web1 ~/api main ✘ 2\n");
    assert_eq!(text("a\x1b\nb", "me"), "ab@web1 ~/api main ✘ 2\n");
}

#[test]
fn the_shells_own_prompt_hides_the_server() {
    let own = PromptFacts {
        shell_prompt: "far> ".into(),
        ..on_server("deploy", "me")
    };
    assert_eq!(own.text(), "far> ");
}

#[test]
fn after_a_switch_the_user_is_always_shown_with_the_server_or_alone() {
    let here = |user: &str| PromptFacts {
        switched_user: Some(user.into()),
        ..facts()
    };
    let folder = PathBuf::from("~").join("code");
    let expected = format!("bob {}\n", folder.display());
    assert_eq!(plain(&here("bob").text()), expected);
    assert_eq!(plain(&here("b\x1bob").text()), expected);
    let there = |user: &str| PromptFacts {
        switched_user: Some(user.into()),
        ..on_server("deploy", "me")
    };
    for user in ["root", "me", "deploy"] {
        let expected = format!("{user}@web1 ~/api");
        assert!(plain(&there(user).text()).starts_with(&expected));
    }
}
