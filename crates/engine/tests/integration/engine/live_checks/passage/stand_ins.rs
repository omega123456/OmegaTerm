use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use crossbeam_channel::{Receiver, unbounded};
use omegaterm_engine::contract::activity::ExitStatus;
use omegaterm_engine::contract::snapshot::PaneSize;
use omegaterm_engine::terminal::pseudo_terminal::{PseudoTerminal, TerminalOutput};
use portable_pty::CommandBuilder;
use tempfile::TempDir;

use super::trial::{self, Interruption, Patience, Route, script};
use super::{SERVER_VARIABLE, route};

const RUNNABLE: u32 = 0o700;
const SHORT_PATIENCE: Patience = Patience {
    login: Some(Duration::from_millis(200)),
    answer: Duration::from_millis(200),
};
const LONGEST_WAIT: Duration = Duration::from_secs(10);
const QUESTION: &str = "password: ";
const PASSWORD: &str = "correct horse";
const ASKS_FOR_A_PASSWORD: &str = "#!/bin/sh
stty -echo
printf 'me@stand-in password: '
IFS= read -r answer
stty echo
printf '\\nwelcome\\n'
[ \"$answer\" = 'correct horse' ] || exit 255
for command; do :; done
exec sh -c \"$command\"
";
const TRIAL_BETWEEN_SETTINGS: &str = "stty -g
\"$0\" --exact --ignored --nocapture \
engine::live_checks::passage::by_hand::a_person_answers_the_login_questions
stty -g
";

struct Misbehaviour {
    script: fn(&str) -> String,
    expected: &'static str,
}

const ECHO_STAYS_ON: Misbehaviour = Misbehaviour {
    script: |secret| script(secret).replace("stty -echo", "stty echo"),
    expected: "the echo stayed on, and typed text came back",
};

const MISBEHAVIOURS: [Misbehaviour; 5] = [
    Misbehaviour {
        script: |secret| script(secret).replace("od -An", "tr \\~ x|od -An"),
        expected: "printable character changed: `~` became `x`",
    },
    Misbehaviour {
        script: |secret| script(secret).replace("od -An", "tr -d \\~|od -An"),
        expected: "printable character lost: `~`",
    },
    Misbehaviour {
        script: |secret| script(secret).replace("od -An", "tr \\\\016 x|od -An"),
        expected: "control character changed: `\\x0e` became `x`",
    },
    Misbehaviour {
        script: |secret| script(secret).replace("od -An", "head -c 512|od -An"),
        expected: "cut, the last 488 characters are missing",
    },
    Misbehaviour {
        script: |secret| script(secret).replace("done;stty raw", "done;exit 3;stty raw"),
        expected: "the trial stopped early, because it ended with status 3",
    },
];

fn differences_of(misbehaviour: &Misbehaviour) -> Vec<String> {
    trial::run(Route {
        script: misbehaviour.script,
        ..route(&["sh", "-c"])
    })
    .unwrap()
}

#[test]
fn each_kind_of_difference_is_named() {
    for misbehaviour in &MISBEHAVIOURS {
        let differences = differences_of(misbehaviour);
        assert_eq!(differences.len(), 1, "{differences:?}");
        assert!(
            differences[0].starts_with(misbehaviour.expected),
            "{differences:?}"
        );
    }
}

#[test]
fn an_echo_is_named_even_if_it_falls_into_a_report() {
    let differences = differences_of(&ECHO_STAYS_ON);
    let is_named = differences
        .iter()
        .any(|difference| difference.starts_with(ECHO_STAYS_ON.expected));
    assert!(is_named, "{differences:?}");
}

#[test]
fn a_login_that_asks_or_fails_ends_the_automatic_trial() {
    let begin = |shell_text: &str| {
        trial::run(Route {
            patience: SHORT_PATIENCE,
            ..route(&["sh", "-c", shell_text])
        })
    };
    assert_eq!(
        begin("printf password:; read -r answer"),
        Err(Interruption::NothingCame)
    );
    assert_eq!(
        begin("echo denied; exit 255"),
        Err(Interruption::Ended(ExitStatus(255)))
    );
}

struct PersonsTerminal {
    terminal: PseudoTerminal,
    outputs: Receiver<TerminalOutput>,
    seen: String,
    _files: TempDir,
}

impl PersonsTerminal {
    fn with_started_trial() -> Self {
        let files = TempDir::new().unwrap();
        let ssh = files.path().join("ssh");
        fs::write(&ssh, ASKS_FOR_A_PASSWORD).unwrap();
        fs::set_permissions(&ssh, fs::Permissions::from_mode(RUNNABLE)).unwrap();
        let usual_folders = env::var_os("PATH").unwrap_or_default();
        let folders = [files.path().into()]
            .into_iter()
            .chain(env::split_paths(&usual_folders));
        let folders: Vec<PathBuf> = folders.collect();

        let mut command = CommandBuilder::new("/bin/sh");
        command.args(["-c", TRIAL_BETWEEN_SETTINGS]);
        command.arg(env::current_exe().unwrap());
        command.cwd(env::current_dir().unwrap());
        command.env("PATH", env::join_paths(folders).unwrap());
        command.env(SERVER_VARIABLE, "stand-in");
        let (sender, outputs) = unbounded();
        let send_output = Arc::new(move |output| {
            let _ = sender.send(output);
        });
        Self {
            terminal: PseudoTerminal::start(command, PaneSize::default(), send_output).unwrap(),
            outputs,
            seen: String::new(),
            _files: files,
        }
    }

    fn wait_for_question(&mut self) {
        while !self.seen.contains(QUESTION) {
            assert!(self.reads_more(), "{}", self.seen);
        }
    }

    fn wait_for_end(&mut self) {
        while self.reads_more() {}
    }

    fn reads_more(&mut self) -> bool {
        let output = self.outputs.recv_timeout(LONGEST_WAIT).unwrap();
        let TerminalOutput::Bytes(bytes) = output else {
            return false;
        };
        self.seen.push_str(&String::from_utf8_lossy(&bytes));
        true
    }

    fn has_its_settings_back(&self) -> bool {
        let mut lines = self.seen.lines().filter(|line| !line.is_empty());
        lines.next() == lines.next_back()
    }
}

#[test]
fn a_person_can_type_a_password_that_is_never_shown() {
    let mut person = PersonsTerminal::with_started_trial();
    person.wait_for_question();
    person.terminal.write(format!("{PASSWORD}\r"));
    person.wait_for_end();

    let seen = &person.seen;
    assert!(seen.contains("welcome"), "{seen}");
    assert!(seen.contains("PASSED: 16 lines with"), "{seen}");
    assert!(!seen.contains(PASSWORD), "{seen}");
    assert!(person.has_its_settings_back(), "{seen}");
}

#[test]
fn a_person_can_stop_the_trial_at_a_question() {
    let mut person = PersonsTerminal::with_started_trial();
    person.wait_for_question();
    person.terminal.write("half a pass\x03");
    person.wait_for_end();

    let seen = &person.seen;
    assert!(seen.contains("it was stopped with Ctrl+C"), "{seen}");
    assert!(!seen.contains("half a pass"), "{seen}");
    assert!(person.has_its_settings_back(), "{seen}");
}
