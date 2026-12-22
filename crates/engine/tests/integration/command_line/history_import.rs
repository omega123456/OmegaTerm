use std::fs;
use std::path::Path;

use omegaterm_engine::command_line::history_import::{HistoryPlaces, import};
use tempfile::TempDir;

const ZSH_HISTORY: &str = ".zsh_history";
const FISH_HISTORY: &str = ".local/share/fish/fish_history";
const POWERSHELL_HISTORY: &str = ".local/share/powershell/PSReadLine/ConsoleHost_history.txt";

struct Home {
    files: TempDir,
}

impl Home {
    fn new() -> Self {
        Self {
            files: TempDir::new().unwrap(),
        }
    }

    fn write(&self, place: &str, text: impl AsRef<[u8]>) {
        let file = self.files.path().join(place);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    fn places(&self) -> HistoryPlaces {
        HistoryPlaces {
            home: self.files.path().into(),
            fish_data: self.files.path().join("data"),
        }
    }

    fn import(&self) -> usize {
        import(&self.places()).unwrap()
    }

    fn own_history(&self) -> String {
        fs::read_to_string(self.files.path().join("data/fish/fish_history")).unwrap()
    }

    fn commands(&self) -> Vec<String> {
        self.own_history()
            .lines()
            .filter_map(|line| line.strip_prefix("- cmd: "))
            .map(Into::into)
            .collect()
    }
}

#[test]
fn histories_are_joined_by_time() {
    let home = Home::new();
    home.write(
        FISH_HISTORY,
        "- cmd: echo fish\n  when: 200\n  paths:\n    - a\n- cmd: echo a\\nb \\\\\n  when: 400\n",
    );
    home.write(
        ZSH_HISTORY,
        ": 100:0;echo zsh\n: 300:5;for n in 1; do\\\necho $n\\\ndone\n",
    );

    assert_eq!(home.import(), 4);
    assert_eq!(
        home.commands(),
        [
            "echo zsh",
            "echo fish",
            r"for n in 1; do\necho $n\ndone",
            r"echo a\nb \\",
        ]
    );
    assert!(
        home.own_history()
            .starts_with("- cmd: echo zsh\n  when: 100\n")
    );
}

#[test]
fn a_zsh_history_without_times_keeps_its_order() {
    let home = Home::new();
    home.write(ZSH_HISTORY, "first\nsecond\nthird\n");
    assert_eq!(home.import(), 3);
    assert_eq!(home.commands(), ["first", "second", "third"]);
}

#[test]
fn accents_in_a_zsh_history_are_decoded() {
    let home = Home::new();
    home.write(ZSH_HISTORY, b": 1:0;echo \xc3\x83\xa1\n");
    home.import();
    assert_eq!(home.commands(), ["echo \u{c1}"]);
}

#[test]
fn powershell_commands_over_several_lines_stay_together() {
    let home = Home::new();
    home.write(
        POWERSHELL_HISTORY,
        "Get-Date\r\nforeach ($n in 1..2) {`\r\n  $n`\r\n}\r\n",
    );
    assert_eq!(home.import(), 2);
    assert_eq!(
        home.commands(),
        ["Get-Date", r"foreach ($n in 1..2) {\n  $n\n}"]
    );
}

#[test]
fn private_and_old_entries_are_left_out() {
    let home = Home::new();
    let mut history = String::from(" private\n\n");
    for number in 0..10_050 {
        history.push_str(&format!("echo {number}\n"));
    }
    home.write(ZSH_HISTORY, history);
    assert_eq!(home.import(), 10_000);
    let commands = home.commands();
    assert_eq!(commands[0], "echo 50");
    assert_eq!(commands[9_999], "echo 10049");
}

#[test]
fn commands_typed_in_omegaterm_stay_the_newest() {
    let home = Home::new();
    home.write("data/fish/fish_history", "- cmd: echo own\n  when: 5\n");
    home.write(ZSH_HISTORY, "echo zsh\n");
    home.import();
    assert_eq!(home.commands(), ["echo zsh", "echo own"]);
}

#[test]
fn nothing_to_import_is_not_a_mistake() {
    assert_eq!(Home::new().import(), 0);
}

#[test]
fn an_unusable_history_is_reported_without_its_text() {
    let home = Home::new();
    home.write("data/fish/fish_history", b"- cmd: secret \xff\xff\n");
    let problem = import(&home.places()).unwrap_err().to_string();
    assert!(problem.contains("could not be read"));
    assert!(!problem.contains("secret"));

    let blocked = Home::new();
    blocked.write("data/fish", "a file in the way");
    assert!(import(&blocked.places()).is_err());
    assert!(Path::new(blocked.files.path()).join("data/fish").is_file());
}
