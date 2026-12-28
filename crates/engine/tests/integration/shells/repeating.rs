use omegaterm_engine::agents::command_words::CommandSyntax;
use omegaterm_engine::shells::remote::repeating::{AnnouncedLogin, TypedCommand};
use omegaterm_engine::terminal::messages::Message;

const BUILT: &str = "ssh -l me -p 2222 web1";

fn login(values: &str) -> AnnouncedLogin {
    let message = Message {
        secret: String::new(),
        kind: "connecting".into(),
        body: format!("number;{values}"),
    };
    AnnouncedLogin::read(&message).unwrap()
}

fn login_with(option_letters: &str) -> AnnouncedLogin {
    login(&format!("web1;web1.example;2222;me;{option_letters}"))
}

struct Typed {
    text: &'static str,
    syntax: CommandSyntax,
    option_letters: &'static str,
}

const fn typed_in_posix(text: &'static str, option_letters: &'static str) -> Typed {
    Typed {
        text,
        syntax: CommandSyntax::Posix,
        option_letters,
    }
}

const fn typed_in_power_shell(text: &'static str, option_letters: &'static str) -> Typed {
    Typed {
        text,
        syntax: CommandSyntax::PowerShell,
        option_letters,
    }
}

impl Typed {
    fn repeated(&self) -> Option<String> {
        login_with(self.option_letters).command_to_repeat(Some(TypedCommand {
            text: self.text,
            syntax: self.syntax,
        }))
    }
}

#[test]
fn a_plain_call_is_repeated_exactly_as_typed() {
    for typed in [
        typed_in_posix("ssh web1", ""),
        typed_in_posix(" ssh  me@web1", ""),
        typed_in_posix("ssh -J jump1,jump2 -i ~/.ssh/key web1", "Ji"),
        typed_in_posix("ssh -i 'key file' -o \"User=me\" web1", "io"),
        typed_in_posix(r"ssh -vi key\ file web1", "vi"),
        typed_in_posix("ssh -- -web1", ""),
        typed_in_power_shell("ssh -i 'it''s mine' web1", "i"),
        typed_in_power_shell(r"ssh -i C:\Users\me\key me@web1", "i"),
        typed_in_power_shell("ssh -i key` file web1", "i"),
    ] {
        assert_eq!(typed.repeated().as_deref(), Some(typed.text));
    }
}

#[test]
fn a_plain_call_is_repeated_as_typed_although_an_alias_adds_options() {
    for typed in [
        typed_in_posix("ssh web1", "p"),
        typed_in_posix("ssh web1", "A"),
        typed_in_posix("ssh -J jump web1", "AJ"),
        typed_in_power_shell("ssh web1", "A"),
    ] {
        assert_eq!(typed.repeated().as_deref(), Some(typed.text));
    }
}

#[test]
fn a_call_that_can_change_its_meaning_is_built_again() {
    for typed in [
        typed_in_posix("s web1", "p"),
        typed_in_posix("ssh $server", ""),
        typed_in_posix("ssh \"$server\"", ""),
        typed_in_posix("ssh $(cat server)", ""),
        typed_in_posix("ssh `cat server`", ""),
        typed_in_posix("ssh web*", ""),
        typed_in_posix("ssh !!", ""),
        typed_in_posix("cd x && ssh web1", ""),
        typed_in_posix("ssh web1; ssh web2", ""),
        typed_in_posix("ssh web1\necho done", ""),
        typed_in_posix("ssh web1\r", ""),
        typed_in_posix("PORT=1 ssh web1", ""),
        typed_in_posix("ssh 'web1", ""),
        typed_in_posix("", ""),
        typed_in_power_shell("ssh @words", ""),
        typed_in_power_shell("ssh $server", ""),
        typed_in_power_shell("if ($true) { ssh web1 }", ""),
    ] {
        assert_eq!(typed.repeated().as_deref(), Some(BUILT), "{}", typed.text);
    }
}

#[test]
fn a_call_with_other_options_is_never_built() {
    for typed in [
        typed_in_posix("s web1", "J"),
        typed_in_posix("s web1", "pvl"),
        typed_in_posix("ssh -i $key web1", "i"),
        typed_in_power_shell("ssh -i $key web1", "i"),
    ] {
        assert_eq!(typed.repeated(), None, "{}", typed.text);
    }
}

#[test]
fn a_login_is_built_only_from_plain_values() {
    let built = |values: &str| login(values).command_to_repeat(None);
    assert_eq!(built("web1;host;2222;me;").as_deref(), Some(BUILT));
    assert_eq!(built("web1;host;2222;me;lp").as_deref(), Some(BUILT));
    assert_eq!(
        built("10.0.0.1;host;22;_my-name.x;").as_deref(),
        Some("ssh -l _my-name.x -p 22 10.0.0.1")
    );
    for unusual in [
        "-web1;host;22;me;",
        ";host;22;me;",
        "web1%20uptime;host;22;me;",
        "web1%3Btouch;host;22;me;",
        "%24(touch);host;22;me;",
        "we%1Bb1;host;22;me;",
        "web1%0A;host;22;me;",
        "b%C3%BCcher;host;22;me;",
        "%3A%3A1;host;22;me;",
        "web1;host;22;-me;",
        "web1;host;22;;",
        "web1;host;22;me%40work;",
        "web1;host;22;1e3;",
        "web1;host;22;.5;",
        "web1;host;;me;",
        "web1;host;-22;me;",
        "web1;host;%2B22;me;",
        "web1;host;022;me;",
        "web1;host;70000;me;",
        "web1;host;ssh;me;",
    ] {
        assert_eq!(built(unusual), None, "{unusual}");
    }
}

#[test]
fn an_announcement_without_letters_repeats_only_what_was_typed() {
    let without_letters = login("web1;host;22;me");
    let typed = TypedCommand {
        text: "ssh -A web1",
        syntax: CommandSyntax::Posix,
    };
    assert_eq!(
        without_letters.command_to_repeat(Some(typed)).as_deref(),
        Some("ssh -A web1")
    );
    let from_alias = TypedCommand {
        text: "s web1",
        ..typed
    };
    assert_eq!(without_letters.command_to_repeat(Some(from_alias)), None);
    assert_eq!(without_letters.command_to_repeat(None), None);
}
