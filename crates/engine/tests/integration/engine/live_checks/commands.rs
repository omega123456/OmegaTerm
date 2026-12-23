use std::env;
use std::path::Path;

use omegaterm_engine::contract::shells::ShellId;

use super::passage::SERVER_VARIABLE;
use crate::engine::pane_tester::default_shell;

pub const ALIAS: &str = "greet";
pub const ALIAS_ANSWER: &str = "hello from an alias";
pub const FAKED_MESSAGE_FILE: &str = "faked-message.txt";

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Place {
    ThisShell,
    Server(String),
    NoServer,
}

#[derive(Clone, Copy)]
pub struct Commands {
    pub shell: fn() -> ShellId,
    pub place: fn() -> Place,
    pub prepare_home: fn(&Path),
    pub change_folder: &'static str,
    pub quotes: &'static str,
    pub quotes_answer: &'static str,
    pub several_lines: &'static str,
    pub make_alias: &'static str,
    pub visible_output: &'static str,
    pub hidden_output: &'static str,
    pub two_programs: fn(u32) -> String,
    pub numbered_rows: &'static str,
    pub fail: &'static str,
    pub failure: i32,
    pub unknown_answer: &'static str,
    pub print: &'static str,
    pub long_line: fn(usize) -> String,
    pub long_line_answer: &'static str,
    pub wait: &'static str,
    pub ask: &'static str,
    pub show_file: &'static str,
    pub here_document: &'static str,
    pub unfinished: &'static str,
    pub rest: &'static str,
}

fn named_server() -> Place {
    env::var(SERVER_VARIABLE).map_or(Place::NoServer, Place::Server)
}

pub const SERVER: Commands = Commands {
    shell: default_shell,
    place: named_server,
    prepare_home: |_| {},
    change_folder: "cd",
    quotes: r#"echo "it's $((40+2))" 'a  b' # a note"#,
    quotes_answer: "it's 42 a  b",
    make_alias: "alias greet='echo hello from an alias'",
    visible_output: "awk 'BEGIN { while (1) { print \"row\"; fflush(); for (step = 0; step < 100000; step++); } }'",
    hidden_output: "sleep 20",
    two_programs: |mark| format!("sleep {mark} & sleep {mark}"),
    numbered_rows: "for row in 1 2 3 4 5 6 7 8 9; do echo \"row $row of nine\"; done",
    several_lines: "for n in 1 2; do\n\techo \"line $n\"\ndone",
    fail: "(exit 7)",
    failure: 7,
    unknown_answer: "not found",
    print: "echo",
    long_line: |length| format!("echo {} | wc -c", "x".repeat(length)),
    long_line_answer: "3001",
    wait: "sleep 20",
    ask: "read answer; echo \"got $answer\"",
    show_file: "cat",
    here_document: "cat <<END\nhello $((1+1))\nEND",
    unfinished: "echo \"first",
    rest: "second\"",
};

#[cfg(unix)]
mod on_mac {
    use std::fs;
    use std::path::Path;

    use omegaterm_engine::contract::shells::ShellId;

    use super::{ALIAS, ALIAS_ANSWER, Commands, Place};

    pub const EXPORTED_VARIABLE: &str = "OMEGA_PLANTED";
    pub const EXPORTED_VALUE: &str = "planted-value-4711";

    pub const ZSH: Commands = Commands {
        shell: || ShellId::Zsh,
        place: || Place::ThisShell,
        prepare_home: |home| write_start_file(&home.join(".zshrc")),
        change_folder: "cd",
        quotes: r#"echo "it's $((40+2))" 'a  b' # a note"#,
        quotes_answer: "it's 42 a  b",
        make_alias: "alias greet='echo hello from an alias'",
        visible_output: "ping -i 0.1 127.0.0.1",
        hidden_output: "sleep 20",
        two_programs: |mark| format!("sleep {mark} & sleep {mark}"),
        numbered_rows: "for row in 1 2 3 4 5 6 7 8 9; do echo \"row $row of nine\"; done",
        several_lines: "for n in 1 2; do\n\techo \"line $n\"\ndone",
        fail: "(exit 7)",
        failure: 7,
        unknown_answer: "command not found: crago",
        print: "echo",
        long_line: |length| format!("echo {} | wc -c", "x".repeat(length)),
        long_line_answer: "3001",
        wait: "sleep 20",
        ask: "read answer; echo \"got $answer\"",
        show_file: "cat",
        here_document: "cat <<END\nhello $((1+1))\nEND",
        unfinished: "echo \"first",
        rest: "second\"",
    };

    pub const BASH: Commands = Commands {
        shell: || ShellId::Bash,
        prepare_home: |home| write_start_file(&home.join(".bash_profile")),
        unknown_answer: "crago: command not found",
        ..ZSH
    };

    fn write_start_file(file: &Path) {
        let text = format!(
            "alias {ALIAS}='echo {ALIAS_ANSWER}'\nexport {EXPORTED_VARIABLE}={EXPORTED_VALUE}\n"
        );
        fs::write(file, text).unwrap();
    }
}

#[cfg(unix)]
pub use on_mac::{BASH, EXPORTED_VALUE, EXPORTED_VARIABLE, ZSH};

#[cfg(windows)]
mod on_windows {
    use omegaterm_engine::contract::shells::{Platform, ShellDescription, ShellId};
    use omegaterm_engine::shells::catalogue::PlacesToLook;

    use super::{Commands, Place, SERVER};

    pub fn first_distribution() -> Option<ShellDescription> {
        PlacesToLook::on_this_computer()
            .shells(Platform::current())
            .into_iter()
            .find(|shell| matches!(shell.id, ShellId::Wsl(_)))
    }

    fn linux_shell() -> ShellId {
        first_distribution().map_or_else(|| ShellId::Wsl("Linux".into()), |shell| shell.id)
    }

    pub const LINUX: Commands = Commands {
        shell: linux_shell,
        place: || Place::ThisShell,
        ..SERVER
    };

    pub const POWER_SHELL: Commands = Commands {
        shell: || ShellId::PowerShell,
        place: || Place::ThisShell,
        prepare_home: |_| {},
        change_folder: "Set-Location -LiteralPath",
        quotes: r#"Write-Output "it's $(40+2)  b" # a note"#,
        quotes_answer: "it's 42  b",
        make_alias: "function greet { 'hello from an alias' }",
        visible_output: "while ($true) { 'row'; Start-Sleep -Milliseconds 10 }",
        hidden_output: "Start-Sleep 20",
        two_programs: |mark| {
            format!(
                "Start-Process ping -ArgumentList '-n {mark} 127.0.0.1' -NoNewWindow; ping -n {mark} 127.0.0.1"
            )
        },
        numbered_rows: "1..9 | ForEach-Object { \"row $_ of nine\" }",
        several_lines: "foreach ($n in 1..2) {\n  \"line $n\"\n}",
        fail: "cmd /c exit 7",
        failure: 7,
        unknown_answer: "crago",
        print: "Write-Output",
        long_line: |length| format!("'{}'.Length + 1", "x".repeat(length)),
        long_line_answer: "3001",
        wait: "Start-Sleep 20",
        ask: "$answer = Read-Host; \"got $answer\"",
        show_file: "Get-Content",
        here_document: "@\"\nhello $(1+1)\n\"@",
        unfinished: "Write-Output \"first",
        rest: "second\"",
    };

    pub const POWER_SHELL_7: Commands = Commands {
        shell: || ShellId::PowerShell7,
        ..POWER_SHELL
    };

    pub const CMD: Commands = Commands {
        shell: || ShellId::Cmd,
        place: || Place::ThisShell,
        prepare_home: |_| {},
        change_folder: "cd /d",
        quotes: "echo \"a  ^b\" & rem a note",
        quotes_answer: "\"a  ^b\"",
        make_alias: "doskey greet=echo hello from an alias",
        visible_output: "for /l %n in () do @echo row",
        hidden_output: "ping -n 20 127.0.0.1 >nul",
        two_programs: |mark| {
            format!("start /b ping -n {mark} 127.0.0.1 >nul & ping -n {mark} 127.0.0.1")
        },
        numbered_rows: "for /l %n in (1,1,9) do @echo row %n of nine",
        several_lines: "for %n in (1 2) do (\n@echo line %n\n)",
        fail: "cmd /c exit 7",
        failure: 0,
        unknown_answer: "crago",
        print: "echo",
        long_line: |length| {
            format!(
                "set \"long={}3001\" & call echo %^long:~{length}%",
                "x".repeat(length)
            )
        },
        long_line_answer: "3001",
        wait: "ping -n 20 127.0.0.1",
        ask: "set /p answer=& call echo got %^answer%",
        show_file: "type",
        here_document: "",
        unfinished: "for %n in (1) do (",
        rest: "echo first)",
    };
}

#[cfg(windows)]
pub use on_windows::{CMD, LINUX, POWER_SHELL, POWER_SHELL_7, first_distribution};
