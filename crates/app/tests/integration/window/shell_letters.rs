use omegaterm_app::window::shell_letters::letters_of;
use omegaterm_engine::contract::shells::ShellId;

const MOST_LETTERS_THAT_FIT: usize = 4;

fn letters_of_container(name: &str) -> String {
    letters_of(&ShellId::Wsl(name.into()))
}

#[test]
fn every_shell_has_its_own_letters() {
    let shells = [
        (ShellId::Zsh, "zsh"),
        (ShellId::Bash, "bash"),
        (ShellId::Fish, "fish"),
        (ShellId::PowerShell, "PS"),
        (ShellId::PowerShell7, "PS7"),
        (ShellId::Cmd, "cmd"),
        (ShellId::GitBash, "git"),
    ];

    for (shell, letters) in shells {
        assert_eq!(letters_of(&shell), letters);
    }
}

#[test]
fn a_container_is_shortened_to_the_beginnings_of_its_words_and_number() {
    let containers = [
        ("shop-backend", "SB"),
        ("Ubuntu-24.04", "U24"),
        ("Ubuntu", "UBU"),
        ("Ubuntu2404", "U24"),
        ("openSUSE-Leap-15.6", "OL15"),
        ("kali-linux", "KL"),
        ("a_shop-with.many words", "ASW"),
        ("2404", "24"),
        ("db", "DB"),
    ];

    for (name, letters) in containers {
        assert_eq!(letters_of_container(name), letters, "{name}");
    }
}

#[test]
fn a_name_of_symbols_shows_its_first_characters() {
    assert_eq!(letters_of_container("-._-"), "-._");
    assert_eq!(letters_of_container("_"), "_");
}

#[test]
fn letters_of_other_languages_are_shortened_too() {
    assert_eq!(letters_of_container("élan-ñandú"), "ÉÑ");
    assert_eq!(letters_of_container("сервер"), "СЕР");
    assert_eq!(letters_of_container("ßtraße"), "SST");
}

#[test]
fn a_very_long_name_stays_short() {
    let long_names = ["word-".repeat(100), "x".repeat(500), "word-123".repeat(80)];

    for name in long_names {
        let length = letters_of_container(&name).chars().count();
        assert!(length <= MOST_LETTERS_THAT_FIT, "{name}");
    }
}
