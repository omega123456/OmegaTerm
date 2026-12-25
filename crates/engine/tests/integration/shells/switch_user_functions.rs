use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;

use omegaterm_engine::folders::BundledFolders;
use tempfile::TempDir;

use super::ssh_function::answers_of;
use crate::engine::remote_shells::newer_bash;
use crate::engine::user_stand_ins::link_harmless_programs;
use crate::scripts_to_run::write_program;

const CASES: &str = include_str!("switch_user_cases.txt");
const MY_SHELL: &str = "/my/shell";
const STAND_IN: &str = r#"#!/bin/sh
ulimit -S -f unlimited
show() {
    for word in "$@"; do
        case $word in
            '' | *' '*) printf " '%s'" "$word" ;;
            *) printf ' %s' "$word" ;;
        esac
    done
}
case ${0##*/} in
    id) echo me; exit ;;
    dscl) echo 'UserShell: /shell/of/me'; exit ;;
    getent) exit 1 ;;
esac
case "$*" in
    *'-n -l'*) echo "asks: ${0##*/}$(show "$@")" >>"$CALLS"; exit "${ANSWER:-0}" ;;
    --help)
        [ "$FORM" = only-c ] || echo --session-command
        [ -n "$LOGS_HELP" ] || exit 0
        ;;
    *-v) eval "${AT_PASSWORD-}" ;;
    '-c cat '*) eval "$2" ;;
esac
echo "${0##*/}$(show "$@")" >>"$CALLS"
"#;
const FUNCTIONS: &str = r#"
omegaterm_folder=$1
programs=$1/programs
export CALLS=$1/calls SHELL=${2-} FORM= LOGS_HELP=
omegaterm_encode() { REPLY=$1; }
omegaterm_tell() { [ "${1%%;*}" != switching ] || told=${1##*;}; }
. "$1/following.sh"
. "$1/switch-user.sh"
omegaterm_is_at_a_terminal() { :; }
trap 'rm -rf "$omegaterm_start_folder"' EXIT
"#;
const DECISIONS: &str = r#"
while IFS='|' read -r call form rest; do
    told=
    FORM=${form// /}
    LOGS_HELP=
    case $call in 'su --help'*) LOGS_HELP=yes ;; esac
    : >"$CALLS"
    eval "$call" >/dev/null
    printf '%s|%s\n' "$told" "$(tail -n 1 "$CALLS")"
done <"$1/cases"
"#;

struct Case {
    call: &'static str,
    form: &'static str,
    user: &'static str,
    started: &'static str,
}

impl Case {
    fn read(line: &'static str) -> Self {
        let mut columns = line.split('|').map(str::trim);
        let mut next = || columns.next().unwrap();
        Self {
            call: next(),
            form: next(),
            user: next(),
            started: next(),
        }
    }

    fn expected(&self) -> String {
        if self.runs_untouched() {
            return format!("|{}", self.call);
        }
        format!("{}|{}", self.user, self.started)
    }

    fn line(&self) -> String {
        format!("{}|{}|\n", self.call, self.form)
    }

    fn is_of_sudo(&self) -> bool {
        self.call.starts_with("sudo")
    }

    fn names_a_program(&self) -> bool {
        self.started.contains("'exec START")
    }

    fn runs_untouched(&self) -> bool {
        self.started == "runs untouched"
    }
}

struct Script<'script> {
    shell: &'script Path,
    person_shell: &'script str,
    lines: &'script str,
}

struct Trial {
    folder: TempDir,
}

impl Trial {
    fn prepared() -> Self {
        let trial = Self {
            folder: TempDir::new().unwrap(),
        };
        let scripts = BundledFolders::of_current_program()
            .unwrap()
            .shell_scripts();
        for functions in ["following.sh", "ssh.sh", "switch-user.sh", "hooks.zsh"] {
            fs::copy(scripts.join(functions), trial.file(functions)).unwrap();
        }
        link_harmless_programs(trial.folder.path());
        fs::create_dir(trial.file("programs")).unwrap();
        let programs = trial.file("programs");
        write_program(&programs.join("stand-in"), STAND_IN);
        for program in ["sudo", "su", "id", "dscl", "getent"] {
            symlink("stand-in", programs.join(program)).unwrap();
        }
        fs::write(trial.file("ssh-start"), "exec sh -c 'ESCAPE NUMBER BELL'\n").unwrap();
        trial
    }

    fn file(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    fn answers(&self, script: &Script<'_>) -> Vec<String> {
        let Script {
            shell,
            person_shell,
            lines,
        } = script;
        fs::write(self.file("script"), format!("{FUNCTIONS}{lines}")).unwrap();
        let path = format!(
            "{}:{}",
            self.file("programs").display(),
            self.file("system").display()
        );
        let output = Command::new(shell)
            .arg(self.file("script"))
            .arg(self.folder.path())
            .arg(person_shell)
            .env("PATH", path)
            .output();
        let programs = self.file("programs").display().to_string();
        let answers = answers_of(&output.unwrap()).into_iter();
        answers
            .map(|answer| with_places(&answer).replace(&programs, "PROGRAMS"))
            .collect()
    }
}

fn with_places(answer: &str) -> String {
    let words = answer.split(' ');
    let is_named_by_chance = |word: &&str| {
        let is_number = word.len() == 32 && word.chars().all(|letter| letter.is_ascii_hexdigit());
        is_number || word.starts_with("/bin/dash") || word.starts_with("/bin/sh")
    };
    let words = words.filter(|word| !is_named_by_chance(word)).map(|word| {
        if word.starts_with("/tmp/omegaterm-start.") {
            return "START";
        }
        word
    });
    words.collect::<Vec<_>>().join(" ")
}

fn expect_every_decision(shell: &str, is_wanted: fn(&Case) -> bool) {
    let cases: Vec<Case> = CASES.lines().map(Case::read).filter(is_wanted).collect();
    let lines: Vec<String> = cases.iter().map(Case::line).collect();
    let trial = Trial::prepared();
    fs::write(trial.file("cases"), lines.concat()).unwrap();
    let answers = trial.answers(&Script {
        shell: Path::new(shell),
        person_shell: MY_SHELL,
        lines: DECISIONS,
    });
    assert_eq!(answers.len(), cases.len(), "{answers:?}");
    for (case, answer) in cases.iter().zip(&answers) {
        let answer = answer.replace("PROGRAMS", "$programs");
        let expected = case.expected().replace("PROGRAMS", "$programs");
        let shown = format!("{} {}", case.call, case.form);
        assert_eq!(
            answer.trim(),
            without_quotes_around_plain_words(&expected),
            "{shown}"
        );
    }
}

fn without_quotes_around_plain_words(call: &str) -> String {
    call.replace("NAME='a value'", "'NAME=a value'")
        .replace("--command='echo hi'", "'--command=echo hi'")
}

fn a_call_of_sudo_with_an_option_for_a_shell_is_followed(shell: &str) {
    expect_every_decision(shell, |case| {
        case.is_of_sudo() && !case.runs_untouched() && !case.names_a_program()
    });
}

fn a_call_of_sudo_with_a_program_that_is_a_shell_is_followed(shell: &str) {
    expect_every_decision(shell, |case| case.is_of_sudo() && case.names_a_program());
}

fn any_other_call_of_sudo_runs_untouched(shell: &str) {
    expect_every_decision(shell, |case| case.is_of_sudo() && case.runs_untouched());
}

fn only_a_call_of_su_that_opens_a_shell_is_followed(shell: &str) {
    expect_every_decision(shell, |case| !case.is_of_sudo());
}

macro_rules! checks_of_the_functions {
    ($shells:expr) => {
        shell_checks! {
            $shells =>
            a_call_of_sudo_with_an_option_for_a_shell_is_followed,
            a_call_of_sudo_with_a_program_that_is_a_shell_is_followed,
            any_other_call_of_sudo_runs_untouched,
            only_a_call_of_su_that_opens_a_shell_is_followed,
            the_start_file_is_readable_for_all_and_changed_only_by_the_person,
            a_link_in_place_of_the_start_file_is_never_used,
            a_link_in_place_of_the_start_folder_is_never_used,
            a_start_file_that_can_not_be_written_is_never_used,
            an_old_start_file_is_refreshed_before_each_use,
            a_start_file_replaced_during_the_password_is_not_used,
            every_file_descriptor_of_the_person_reaches_su,
            sudo_is_asked_with_the_options_for_user_group_and_prompt,
            the_shell_of_the_account_is_used_if_the_variable_names_none,
        }
    };
}

mod in_bash {
    use crate::shell_checks::shell_checks;

    checks_of_the_functions!(["/bin/bash"]);
}

mod in_zsh {
    use crate::shell_checks::shell_checks;

    checks_of_the_functions!(["/bin/zsh"]);
}

mod in_newer_bash {
    use crate::shell_checks::shell_checks;

    checks_of_the_functions!(super::newer_bash());
}

const CALLS_WITH_OPTIONS: &str = r#"
. "$1/following.sh"
. "$1/switch-user.sh"
omegaterm_is_at_a_terminal() { :; }
for call in 'sudo -s' 'sudo su - bob' 'su' 'sudo ls'; do
    eval "$call"
    tail -n 1 "$CALLS"
done
rm -r "$omegaterm_start_folder"
"#;

fn expect_the_same_calls_with(options: &str) {
    let answers = Trial::prepared().answers(&Script {
        shell: Path::new("/bin/zsh"),
        person_shell: MY_SHELL,
        lines: &format!("{options}\n{CALLS_WITH_OPTIONS}"),
    });
    let expected = [
        "sudo -s exec START no-login /my/shell",
        "sudo su - bob --session-command 'exec START login own'",
        "su --session-command 'exec START no-login own'",
        "sudo ls",
    ];
    assert_eq!(answers, expected);
}

const CALLS_WITH_ASSIGNMENTS_ANYWHERE: &str = r#"
set -k
for call in 'su' 'su - bob' 'sudo -s' 'sudo su - bob'; do
    eval "$call"
    tail -n 1 "$CALLS"
done
set +k
su
tail -n 1 "$CALLS"
"#;

fn expect_plain_calls_with_assignments_anywhere(shell: &str) {
    let answers = Trial::prepared().answers(&Script {
        shell: Path::new(shell),
        person_shell: MY_SHELL,
        lines: CALLS_WITH_ASSIGNMENTS_ANYWHERE,
    });
    let expected = [
        "su",
        "su - bob",
        "sudo -s",
        "sudo su - bob",
        "su --session-command 'exec START no-login own'",
    ];
    assert_eq!(answers, expected);
}

#[test]
fn bash_runs_every_call_untouched_while_it_takes_assignments_anywhere() {
    expect_plain_calls_with_assignments_anywhere("/bin/bash");
}

#[test]
fn a_newer_bash_runs_every_call_untouched_while_it_takes_assignments_anywhere() {
    if let Some(bash) = newer_bash() {
        expect_plain_calls_with_assignments_anywhere(&bash);
    }
}

struct Lines<'line> {
    typed: &'line [&'line str],
    expected: &'line str,
}

const LINES_WITHOUT_A_NEW_SHELL: Lines<'_> = Lines {
    typed: &[
        "sudo vim",
        "sudo vim $file",
        "sudo -u $user vim",
        "sudo $options vim",
        "sudo -s ls",
        "su -c 'echo hi' bob",
        "command sudo vim",
        "cd shop && sudo vim notes",
        "sudo vim 2>/dev/null; ls",
        "sudo ls | cat",
        "for file in *; do sudo vim $file; done",
        "sudo vim ~/notes",
        "sudo ls =zsh",
        "sudo ls *.nothing",
    ],
    expected: "running: command command",
};
const LINES_THAT_MAY_OPEN_A_SHELL: Lines<'_> = Lines {
    typed: &[
        "ls",
        "ls *.nothing",
        "sudo -s",
        "su",
        "sudo -p '' -s",
        "sudo -s $options",
        "sudo -u $user -s",
        "sudo $options",
        "sudo ~/bin/zsh",
        "sudo =zsh",
        "su $user",
        "sudo vim; sudo -s",
        "sudo ls; su",
        "sudo -s 2>file",
        "(sudo -s)",
        "if true; then sudo su - bob; fi",
        "NAME=value sudo -i",
        "sudo() { echo mine; }",
        "alias sudo='sudo '",
        "unfunction sudo",
    ],
    expected: "running: function function",
};
const DECISIONS_ABOUT_LINES: &str = r#"
source "$1/hooks.zsh"; preexec_functions=()
omegaterm_tell() { told=$1; }
while IFS= read -r -d '' line; do
    told=
    omegaterm_running "$line" "$line" "$line"
    echo "$told: $(whence -w sudo su | sed 's/.*: //' | paste -s -d ' ' -)"
    omegaterm_bring_back_functions
    whence -w sudo su | grep -c function
done <"$1/cases"
"#;

fn expect_functions_during(lines: &Lines<'_>, options: &str) {
    let Lines { typed, expected } = lines;
    let trial = Trial::prepared();
    fs::write(trial.file("cases"), typed.join("\0") + "\0").unwrap();
    let answers = trial.answers(&Script {
        shell: Path::new("/bin/zsh"),
        person_shell: MY_SHELL,
        lines: &format!("{options}\n{DECISIONS_ABOUT_LINES}"),
    });
    assert_eq!(answers.len(), typed.len() * 2, "{options}");
    for (line, answer) in typed.iter().zip(answers.chunks(2)) {
        assert_eq!(answer, [*expected, "2"], "{line} after {options}");
    }
}

#[test]
fn zsh_runs_the_real_programs_for_a_line_that_opens_no_shell() {
    expect_functions_during(&LINES_WITHOUT_A_NEW_SHELL, "");
}

#[test]
fn zsh_runs_the_functions_for_a_line_that_may_open_a_shell() {
    expect_functions_during(&LINES_THAT_MAY_OPEN_A_SHELL, "");
}

const MOST_CALLS_TO_CHECK: usize = 20;
const WORDS_IN_A_LONG_HERE_DOCUMENT: usize = 200;

fn line_with_calls_of_sudo(count: usize) -> String {
    vec!["sudo ls"; count].join("; ")
}

fn here_document_with_calls_of_sudo(count: usize) -> String {
    let calls = "sudo ls\n".repeat(count);
    format!("cat <<END\n{calls}END")
}

#[test]
fn zsh_runs_the_real_programs_for_a_line_with_as_many_calls_as_it_checks() {
    let line = line_with_calls_of_sudo(MOST_CALLS_TO_CHECK);
    let lines = Lines {
        typed: &[&line],
        expected: "running: command command",
    };
    expect_functions_during(&lines, "");
}

#[test]
fn zsh_runs_the_functions_for_a_line_with_more_calls_than_it_checks() {
    let one_call_too_many = line_with_calls_of_sudo(MOST_CALLS_TO_CHECK + 1);
    let long_here_document = here_document_with_calls_of_sudo(WORDS_IN_A_LONG_HERE_DOCUMENT);
    let calls = line_with_calls_of_sudo(MOST_CALLS_TO_CHECK);
    let shell_after_the_calls = format!("{calls}; sudo -s");
    let lines = Lines {
        typed: &[
            &one_call_too_many,
            &long_here_document,
            &shell_after_the_calls,
        ],
        expected: "running: function function",
    };
    expect_functions_during(&lines, "");
}

const VARIABLES_LEFT_AFTER_A_CHECK: &str = r#"
source "$1/hooks.zsh"; preexec_functions=()
omegaterm_tell() { :; }
REPLY= line= name=
separators=$IFS
before=() after=()
before=(${(k)parameters})
for line in 'sudo -u bob -g staff -p x bash -l' 'sudo su - bob' 'su -s /bin/sh bob' 'sudo -s'; do
    omegaterm_running "$line" "$line" "$line"
    omegaterm_bring_back_functions
done
after=(${(k)parameters})
for name in ${after:|before}; do echo "$name"; done
[[ $IFS == "$separators" && -z $REPLY ]] && echo unchanged
"#;

#[test]
fn zsh_keeps_no_variable_of_the_check_of_a_line() {
    let answers = Trial::prepared().answers(&Script {
        shell: Path::new("/bin/zsh"),
        person_shell: MY_SHELL,
        lines: VARIABLES_LEFT_AFTER_A_CHECK,
    });
    assert_eq!(answers, ["unchanged"]);
}

macro_rules! zsh_with_options_of_other_shells {
    ($($name:ident: $options:literal),+ $(,)?) => {
        $(
            mod $name {
                use super::*;

                #[test]
                fn zsh_follows_the_same_calls() {
                    expect_the_same_calls_with($options);
                }

                #[test]
                fn zsh_decides_the_same_about_a_line() {
                    expect_functions_during(&LINES_WITHOUT_A_NEW_SHELL, $options);
                    expect_functions_during(&LINES_THAT_MAY_OPEN_A_SHELL, $options);
                }
            }
        )+
    };
}

zsh_with_options_of_other_shells! {
    with_builtins_of_posix: "setopt posix_builtins",
    with_split_words: "setopt sh_word_split",
    with_patterns_in_values: "setopt glob_subst",
    with_patterns_of_sh: "setopt sh_glob",
    with_quotes_of_csh: "setopt csh_junkie_quotes",
    with_comments_while_typing: "setopt interactive_comments",
    as_sh: "emulate sh",
    as_ksh: "emulate ksh",
}

const NOTICED_FAILURES: &str = r#"
source "$1/hooks.zsh"; preexec_functions=()
omegaterm_tell() { :; }
trap 'echo failed >>"$omegaterm_folder/failures"' ZERR
count_failures_of() {
    : >"$omegaterm_folder/failures"
    "$@"
    grep -c failed "$omegaterm_folder/failures" || :
}
for line in ls 'sudo ls' 'sudo -s' 'sudo ls; unfunction sudo'; do
    count_failures_of omegaterm_running "$line" "$line" "$line"
    eval "$line" >/dev/null
    count_failures_of omegaterm_ready
done
"#;

#[test]
fn a_trap_of_the_person_for_failures_runs_no_more_often_than_before_sudo_was_followed() {
    let answers = Trial::prepared().answers(&Script {
        shell: Path::new("/bin/zsh"),
        person_shell: MY_SHELL,
        lines: NOTICED_FAILURES,
    });
    let failures_of_running_and_ready = ["0", "1"];
    assert_eq!(answers, failures_of_running_and_ready.repeat(4));
}

const START_FILE: &str = r#"
sudo -s
first=$omegaterm_start_folder
cat "$first/start"
ls -l "$first/start" "$1/start-folder" | cut -c 1-10
ls -ld "$first" | cut -c 1-10
[ "$(cat "$1/start-folder")" = "$first" ] && echo noted
su
[ "$omegaterm_start_folder" = "$first" ] && echo used again
rm "$first/start"
sudo -s
[ "$omegaterm_start_folder" != "$first" ] && [ ! -e "$first" ] && echo made anew
[ -s "$omegaterm_start_folder/start" ] && echo complete
"#;

fn the_start_file_is_readable_for_all_and_changed_only_by_the_person(shell: &str) {
    let answers = Trial::prepared().answers(&Script {
        shell: Path::new(shell),
        person_shell: MY_SHELL,
        lines: START_FILE,
    });
    let expected = [
        "\u{1b} $1 \u{7}",
        "-rw-r--r--",
        "-rw-------",
        "drwxr-xr-x",
        "noted",
        "used again",
        "made anew",
        "complete",
    ];
    assert_eq!(answers, expected);
}

const START_FILE_REPLACED_BY_A_LINK: &str = r#"
sudo -s
first=$omegaterm_start_folder
echo 'something else' >"$1/other"
rm "$first/start"
ln -s "$1/other" "$first/start"
sudo -s
[ "$omegaterm_start_folder" != "$first" ] && echo made anew
[ -L "$omegaterm_start_folder/start" ] || echo no link
cat "$omegaterm_start_folder/start" "$1/other"
second=$omegaterm_start_folder
su
[ "$omegaterm_start_folder" = "$second" ] && echo used again
rm -r "$first"
"#;
const START_FOLDER_REPLACED_BY_A_LINK: &str = r#"
sudo -s
first=$omegaterm_start_folder
mkdir "$1/other"
echo 'something else' >"$1/other/start"
rm -r "$first"
ln -s "$1/other" "$first"
sudo -s
[ "$omegaterm_start_folder" != "$first" ] && echo made anew
[ -L "$omegaterm_start_folder" ] || echo no link
cat "$omegaterm_start_folder/start" "$1/other/start"
second=$omegaterm_start_folder
su
[ "$omegaterm_start_folder" = "$second" ] && echo used again
rm "$first"
"#;

fn expect_no_use_of_a_link(shell: &str, lines: &str) {
    let answers = Trial::prepared().answers(&Script {
        shell: Path::new(shell),
        person_shell: MY_SHELL,
        lines,
    });
    let expected = [
        "made anew",
        "no link",
        "\u{1b} $1 \u{7}",
        "something else",
        "used again",
    ];
    assert_eq!(answers, expected);
}

fn a_link_in_place_of_the_start_file_is_never_used(shell: &str) {
    expect_no_use_of_a_link(shell, START_FILE_REPLACED_BY_A_LINK);
}

fn a_link_in_place_of_the_start_folder_is_never_used(shell: &str) {
    expect_no_use_of_a_link(shell, START_FOLDER_REPLACED_BY_A_LINK);
}

const START_FILE_THAT_CAN_NOT_BE_WRITTEN: &str = r#"
seq 1000 >"$1/ssh-start"
trap '' XFSZ
for blocks in 0 1; do
    ulimit -S -f $blocks
    sudo -s
    ulimit -S -f unlimited
    tail -n 1 "$CALLS"
    [ -e "$(cat "$1/start-folder")/start" ] || echo nothing left
    rm "$1/start-folder"
done
sudo -s
tail -n 1 "$CALLS"
[ -s "$omegaterm_start_folder/start" ] && echo complete
"#;

fn a_start_file_that_can_not_be_written_is_never_used(shell: &str) {
    let answers = Trial::prepared().answers(&Script {
        shell: Path::new(shell),
        person_shell: MY_SHELL,
        lines: START_FILE_THAT_CAN_NOT_BE_WRITTEN,
    });
    let expected = [
        "sudo -s",
        "nothing left",
        "sudo -s",
        "nothing left",
        "sudo -s exec START no-login /my/shell",
        "complete",
    ];
    assert_eq!(answers, expected);
}

const OLD_START_FILE: &str = r#"
touch -t 202101010000 "$1/long ago"
sudo -s
touch -t 202001010000 "$omegaterm_start_folder" "$omegaterm_start_folder/start"
first=$omegaterm_start_folder
sudo -s
for place in "$first" "$first/start"; do
    [ "$place" -nt "$1/long ago" ] && echo refreshed
done
[ "$omegaterm_start_folder" = "$first" ] && echo used again
"#;

fn an_old_start_file_is_refreshed_before_each_use(shell: &str) {
    let answers = Trial::prepared().answers(&Script {
        shell: Path::new(shell),
        person_shell: MY_SHELL,
        lines: OLD_START_FILE,
    });
    let expected = ["refreshed", "refreshed", "used again"];
    assert_eq!(answers, expected);
}

const START_FILE_REPLACED_DURING_THE_PASSWORD: &str = r#"
su
export ANSWER=1 AT_PASSWORD="rm '$omegaterm_start_folder/start'"
sudo su - bob
tail -n 1 "$CALLS"
omegaterm_sudo_forgets_passwords=
su
echo 'something else' >"$1/other"
AT_PASSWORD="ln -sf '$1/other' '$omegaterm_start_folder/start'"
sudo bash
tail -n 1 "$CALLS"
"#;

fn a_start_file_replaced_during_the_password_is_not_used(shell: &str) {
    let answers = Trial::prepared().answers(&Script {
        shell: Path::new(shell),
        person_shell: MY_SHELL,
        lines: START_FILE_REPLACED_DURING_THE_PASSWORD,
    });
    let expected = ["sudo su - bob", "sudo bash"];
    assert_eq!(answers, expected);
}

const DESCRIPTORS_OF_THE_PERSON: &str = r#"
echo 'the text of the file' >"$1/text"
su -c 'cat <&3' bob 3<"$1/text"
su -c 'cat <&9' bob 9<"$1/text"
su - bob 9<"$1/text"
tail -n 1 "$CALLS"
"#;

fn every_file_descriptor_of_the_person_reaches_su(shell: &str) {
    let answers = Trial::prepared().answers(&Script {
        shell: Path::new(shell),
        person_shell: MY_SHELL,
        lines: DESCRIPTORS_OF_THE_PERSON,
    });
    let expected = ["the text of the file", "the text of the file", "su - bob"];
    assert_eq!(answers, expected);
}

const ANSWERS_OF_SUDO: &str = r#"
sudo su
ANSWER=1 sudo -EH -u carol -p 'my prompt' -T 5 su bob
omegaterm_sudo_forgets_passwords=yes
ANSWER=1 sudo bash
cat "$CALLS"
"#;

fn sudo_is_asked_with_the_options_for_user_group_and_prompt(shell: &str) {
    let answers = Trial::prepared().answers(&Script {
        shell: Path::new(shell),
        person_shell: MY_SHELL,
        lines: ANSWERS_OF_SUDO,
    });
    let with_start = "su --session-command 'exec START no-login own'";
    let expected = [
        "asks: sudo -n -l".into(),
        format!("asks: sudo -n -l {with_start}"),
        format!("sudo {with_start}"),
        "asks: sudo -u carol -p 'my prompt' -n -l".into(),
        "sudo -u carol -p 'my prompt' -v".into(),
        "asks: sudo -u carol -p 'my prompt' -n -l".into(),
        "sudo -EH -u carol -p 'my prompt' -T 5 su bob --session-command 'exec START no-login own'"
            .into(),
        "sudo bash -c 'exec START no-login bash'".into(),
    ];
    assert_eq!(answers, expected);
}

const UNKNOWN_SHELL_OF_PERSON: &str = r#"
sudo -s
cat "$CALLS"
"#;

fn the_shell_of_the_account_is_used_if_the_variable_names_none(shell: &str) {
    let answers = Trial::prepared().answers(&Script {
        shell: Path::new(shell),
        person_shell: "",
        lines: UNKNOWN_SHELL_OF_PERSON,
    });
    assert_eq!(answers, ["sudo -s exec START no-login /shell/of/me"],);
}
