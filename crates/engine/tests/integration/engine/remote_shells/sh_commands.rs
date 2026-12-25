use std::fs;

use omegaterm_engine::contract::activity::{ExitStatus, PaneActivity};
use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::input::NamedKey;
use omegaterm_engine::contract::shells::CommandLineKind;

use super::super::pane_tester::{PaneTester, rows_text};
use super::{
    DASH, Linux, SH, newer_bash, private_folders, real_command_line, type_and_press_tab, waiting_in,
};

const LONG_WORD_LENGTH: usize = 3000;
const UNFINISHED_WORD_LENGTH: usize = 1200;
const TYPED_WORDS_OF_OMEGATERM: [&str; 3] = ["omegaterm", "eval", "/dev/null"];
const QUESTION_ABOUT_THE_CURSOR: &str = "\x1b[6n";
const SHELL_THAT_ASKS_FOR_THE_CURSOR: &str = r#"#!/bin/dash
[ -t 0 ] || exec /bin/dash "$@"
exec /usr/bin/python3 "$HOME/asks-for-the-cursor.py"
"#;
const ASKS_FOR_THE_CURSOR: &str = r#"
import os, pty, re, select, sys, tty
shell, terminal = pty.fork()
if shell == 0:
    os.execv("/bin/dash", ["dash", "-i"])
tty.setraw(0)
is_at_prompt = False
while True:
    ready = select.select([0, terminal], [], [])[0]
    if terminal in ready:
        try:
            output = os.read(terminal, 65536)
        except OSError:
            output = b""
        if not output:
            break
        is_at_prompt = is_at_prompt or b"listening\x07" in output
        os.write(1, output.replace(b"listening\x07", b"listening\x07\x1b[6n"))
    if 0 in ready:
        keys = os.read(0, 65536)
        if not keys:
            break
        for piece in re.findall(rb"[^\r]+|\r", keys):
            if is_at_prompt:
                piece = re.sub(rb"\x1b\[\d+;\d+R", b"", piece)
            is_at_prompt = is_at_prompt and piece != b"\r"
            os.write(terminal, piece)
os.close(terminal)
sys.exit(os.waitstatus_to_exitcode(os.waitpid(shell, 0)[1]))
"#;

macro_rules! in_every_sh {
    ($($check:ident),+ $(,)?) => {
        mod in_sh {
            $(
                #[test]
                fn $check() {
                    super::$check(super::SH);
                }
            )+
        }

        mod in_dash {
            $(
                #[test]
                fn $check() {
                    super::$check(super::DASH);
                }
            )+
        }
    };
}

in_every_sh! {
    a_command_of_several_lines_runs_once_and_reports_its_status,
    a_loop_can_be_typed_line_by_line,
    a_here_document_arrives_unchanged,
    a_long_command_runs_once_and_reports_its_status,
    an_unfinished_long_command_goes_on_in_the_command_line,
    an_unfinished_command_with_accents_goes_on_in_the_command_line,
    text_with_accents_can_be_typed_line_by_line,
    a_mistake_is_explained_once,
    tab_changes_no_status,
    nothing_that_omegaterm_types_is_ever_shown,
    the_startup_files_of_sh_are_loaded,
    a_child_shell_loads_the_file_of_the_person_and_no_hooks,
    a_temporary_folder_that_can_not_be_written_is_replaced,
}

fn count_of_rows(tester: &PaneTester, wanted: &str) -> usize {
    let output = tester.output();
    output.lines().filter(|row| *row == wanted).count()
}

fn a_command_of_several_lines_runs_once_and_reports_its_status(login_shell: &str) {
    let tester = waiting_in(login_shell);
    let finished = tester.run("{\necho one\n(exit 3)\necho \"was $?\"\n\n(exit 4)\n}");
    assert_eq!(finished.exit_status, ExitStatus(4));
    let output = tester.output();
    assert!(output.contains("}\none\nwas 3\n"), "{output}");
    assert_eq!(output.matches("echo one").count(), 1, "{output}");
    assert_eq!(tester.finished_commands().len(), 1);
}

#[test]
fn several_commands_in_one_text_report_the_status_of_the_last() {
    let tester = waiting_in(DASH);
    let finished = tester.run("echo one\n(exit 3)\necho \"was $?\"\n\n(exit 4)");
    assert_eq!(finished.exit_status, ExitStatus(4));
    let output = tester.output();
    assert!(output.contains("(exit 4)\none\nwas 3\n"), "{output}");
    assert_eq!(output.matches("echo one").count(), 1, "{output}");
    assert_eq!(tester.finished_commands().len(), 1);
}

fn a_loop_can_be_typed_line_by_line(login_shell: &str) {
    let tester = waiting_in(login_shell);
    for (line, rows) in [("for n in 1 2", 3), ("do", 4), ("echo \"turn $n\"", 5)] {
        tester.enter(line);
        tester.wait_until("a line is added", |tester| {
            tester.command_line_rows() == rows
        });
        assert_eq!(tester.activity(), PaneActivity::WaitingForCommand);
    }
    tester.enter("done; (exit 6)");
    tester.wait_for_output("\nturn 1\nturn 2\n");
    tester.wait_for_command_line();
    let finished = tester.finished_commands();
    assert_eq!(finished.len(), 1);
    assert_eq!(finished[0].exit_status, ExitStatus(6));
    assert_eq!(count_of_rows(&tester, "turn 1"), 1);
}

fn a_here_document_arrives_unchanged(login_shell: &str) {
    let tester = waiting_in(login_shell);
    let text = "first $((1 + 1))\n~.\n\n  'quoted' \\\\ \"text\"";
    let finished = tester.run(&format!("cat >typed <<END; (exit 2)\n{text}\nEND"));
    assert_eq!(finished.exit_status, ExitStatus(2));
    let typed = tester.home.join("linux/typed");
    let expected = "first 2\n~.\n\n  'quoted' \\ \"text\"\n";
    assert_eq!(fs::read_to_string(&typed).unwrap(), expected);

    tester.run("cat >typed <<'END'\n\tindented é\n$HOME\nEND");
    let expected = "\tindented é\n$HOME\n";
    assert_eq!(fs::read_to_string(&typed).unwrap(), expected);
}

fn a_long_command_runs_once_and_reports_its_status(login_shell: &str) {
    let tester = waiting_in(login_shell);
    tester.run("(exit 7)");
    let long_word = "long".repeat(LONG_WORD_LENGTH / 4);
    let command = format!("echo \"was $?\" >>typed; echo '{long_word}' >>typed; (exit 5)");
    let finished = tester.run(&command);
    assert_eq!(finished.exit_status, ExitStatus(5));
    assert_eq!(finished.text.as_deref(), Some(command.as_str()));
    let typed = fs::read_to_string(tester.home.join("linux/typed")).unwrap();
    assert_eq!(typed, format!("was 7\n{long_word}\n"));
}

fn expect_that_it_goes_on(login_shell: &str, begin: &str) {
    let tester = waiting_in(login_shell);
    tester.ask_text(&format!("echo '{begin}"));
    tester.wait_until("all is typed", |tester| {
        tester.command_line().replace('\n', "").contains(begin)
    });
    let typed_rows = tester.command_line_rows();
    tester.press_named(NamedKey::Enter);
    tester.wait_until("the command goes on", |tester| {
        tester.command_line_rows() == typed_rows + 1
    });
    assert_eq!(tester.activity(), PaneActivity::WaitingForCommand);
    assert_eq!(tester.finished_commands().len(), 0);
    tester.enter("end' >typed");
    let typed = tester.home.join("linux/typed");
    tester.wait_until("the command has finished", |tester| {
        tester.finished_commands().len() == 1
    });
    let expected = format!("{begin}\nend\n");
    assert_eq!(fs::read_to_string(typed).unwrap(), expected);
}

fn an_unfinished_long_command_goes_on_in_the_command_line(login_shell: &str) {
    expect_that_it_goes_on(login_shell, &"long".repeat(UNFINISHED_WORD_LENGTH / 4));
}

fn an_unfinished_command_with_accents_goes_on_in_the_command_line(login_shell: &str) {
    expect_that_it_goes_on(login_shell, "é日");
}

fn text_with_accents_can_be_typed_line_by_line(login_shell: &str) {
    let tester = waiting_in(login_shell);
    let lines = ["cat >typed \\", "<<END \\", "&& echo é", "à", "\tthe text"];
    for (position, line) in lines.iter().enumerate() {
        tester.enter(line);
        tester.wait_until("a line is added", |tester| {
            tester.command_line_rows() == position + 3
        });
    }
    tester.enter("END");
    tester.wait_for_output("\né\n");
    let typed = fs::read_to_string(tester.home.join("linux/typed")).unwrap();
    assert_eq!(typed, "à\n\tthe text\n");
}

fn a_mistake_is_explained_once(login_shell: &str) {
    let tester = waiting_in(login_shell);
    for mistake in ["echo (", "echo ( é"] {
        let finished = tester.run(mistake);
        assert_ne!(finished.exit_status, ExitStatus::SUCCESS);
    }
    let output = tester.output().to_lowercase();
    assert!(output.matches("syntax error").count() >= 2, "{output}");
    tester.run("echo still works");
    assert_eq!(count_of_rows(&tester, "still works"), 1);
}

fn tab_changes_no_status(login_shell: &str) {
    let tester = waiting_in(login_shell);
    tester.run("(exit 7)");
    type_and_press_tab(&tester, "cat plai");
    tester.wait_for_typed("cat plain");
    assert!(tester.command_line().contains("exit 7"));
    tester.press_control('u');
    tester.run("echo \"still $?\"");
    assert_eq!(count_of_rows(&tester, "still 7"), 1);

    tester.run("set -e");
    tester.run("! true");
    type_and_press_tab(&tester, "cat plai");
    tester.wait_for_typed("cat plain");
    tester.press_control('u');
    tester.run("echo \"still alive $?\"");
    assert_eq!(count_of_rows(&tester, "still alive 1"), 1);
}

fn nothing_that_omegaterm_types_is_ever_shown(login_shell: &str) {
    let tester = waiting_in(login_shell);
    tester.run("for n in 1 2; do\n  echo one $n\ndone");
    tester.run(&format!("echo {} | cat", "word ".repeat(300)));
    type_and_press_tab(&tester, "cat plai");
    tester.wait_for_typed("cat plain");
    tester.press_named(NamedKey::Enter);
    tester.wait_until("the last command has finished", |tester| {
        tester.finished_commands().len() == 3
    });
    for event in tester.pane_events() {
        let PaneEvent::ScreenChanged(snapshot) = event else {
            continue;
        };
        let shown = rows_text(&snapshot.output_rows);
        for word in TYPED_WORDS_OF_OMEGATERM {
            assert!(!shown.contains(word), "{shown}");
        }
        assert!(shown.matches("echo one").count() <= 1, "{shown}");
    }
}

#[test]
fn a_program_reads_what_is_typed_between_two_lines() {
    let tester = waiting_in(DASH);
    tester.enter("printf 'name? '; read -r name\necho \"hello $name\"");
    tester.wait_for_output("name?");
    tester.enter("someone");
    tester.wait_for_output("\nhello someone\n");
    tester.wait_for_command_line();
    assert_eq!(tester.finished_commands().len(), 1);
}

fn with_startup_files(script: String) -> String {
    let files = r#"cd "$HOME"
echo 'steps="${steps}environment "' >of-environment
echo 'steps="${steps}profile "; export ENV="\$HOME/of-profile"' >>.profile
echo 'steps="${steps}last "; alias last-alias=true' >of-profile
export ENV='$HOME/of-environment'"#;
    script.replacen("cd \"$HOME\"", files, 1)
}

fn the_startup_files_of_sh_are_loaded(login_shell: &str) {
    let tester = Linux::with_changed_script(login_shell, with_startup_files).waiting();
    tester.run("last-alias && echo \"loaded: $steps\"");
    assert_eq!(count_of_rows(&tester, "loaded: profile last"), 1);
}

fn with_a_file_for_interactive_shells(script: String) -> String {
    let files = r#"cd "$HOME"
echo 'echo the file of the person' >of-person
export ENV="$HOME/of-person""#;
    script.replacen("cd \"$HOME\"", files, 1)
}

fn a_child_shell_loads_the_file_of_the_person_and_no_hooks(login_shell: &str) {
    let linux = Linux::with_changed_script(login_shell, with_a_file_for_interactive_shells);
    let tester = linux.waiting();
    assert_eq!(count_of_rows(&tester, "the file of the person"), 1);
    let prompts = || linux.recorded().matches(";ready;").count();
    let prompts_before = prompts();
    tester.enter("$SHELL");
    tester.wait_until("the child has loaded its file", |tester| {
        count_of_rows(tester, "the file of the person") == 2 && tester.output().ends_with("$\n")
    });
    tester.enter("echo \"child: ${omegaterm_folder-none}\"; exit 6");
    tester.wait_for_command_line();
    let finished = tester.finished_commands();
    assert_eq!(finished.len(), 1);
    assert_eq!(finished[0].exit_status, ExitStatus(6));
    assert_eq!(count_of_rows(&tester, "child: none"), 1);
    assert_eq!(prompts(), prompts_before + 1);
}

fn without_a_temporary_folder(script: String) -> String {
    script.replace("TMPDIR=\"$HOME/tmp\"", "TMPDIR=/missing/folder")
}

fn a_temporary_folder_that_can_not_be_written_is_replaced(login_shell: &str) {
    let tester = Linux::with_changed_script(login_shell, without_a_temporary_folder).waiting();
    tester.run("echo \"$omegaterm_folder\" >folder");
    let folder = fs::read_to_string(tester.home.join("linux/folder")).unwrap();
    let folder = folder.trim_end();
    assert!(folder.starts_with("/tmp/omegaterm."), "{folder}");
    assert_eq!(private_folders(&tester), 0);
    tester.enter("exit");
    tester.wait_until("the pane is closed", |tester| {
        tester.pane_events().contains(&PaneEvent::Closed)
    });
    assert!(!fs::exists(folder).unwrap());
}

#[test]
fn control_c_drops_the_lines_that_were_not_sent() {
    let tester = waiting_in(DASH);
    tester.enter("echo begins; sleep 20\necho never");
    tester.wait_for_output("\nbegins\n");
    tester.wait_until("the program is in front", PaneTester::is_program_in_front);
    tester.press_control('c');
    tester.wait_until("the command has finished", |tester| {
        tester.finished_commands().len() == 1
    });
    let finished = tester.finished_commands();
    assert_eq!(finished[0].exit_status, ExitStatus(130));
    tester.run("echo goes on");
    let output = tester.output();
    assert!(!output.contains("\nnever\n"), "{output}");
    assert_eq!(count_of_rows(&tester, "goes on"), 1);
}

fn with_a_newer_bash_as_sh(script: String) -> String {
    let own_shell = format!(
        "cd \"$HOME\"\nln -s '{}' bin/sh\nexport SHELL=\"$HOME/bin/sh\"",
        newer_bash().unwrap()
    );
    with_startup_files(script).replacen("cd \"$HOME\"", &own_shell, 1)
}

#[test]
fn an_sh_that_is_a_newer_bash_has_a_command_line() {
    if newer_bash().is_none() {
        return;
    }
    let tester = Linux::with_changed_script(SH, with_a_newer_bash_as_sh).waiting();
    let finished = tester.run("last-alias && echo \"loaded: $steps\"; (exit 4)");
    assert_eq!(finished.exit_status, ExitStatus(4));
    assert_eq!(count_of_rows(&tester, "loaded: profile last"), 1);
}

fn with_ksh_as_sh(script: String) -> String {
    let own_shell = "cd \"$HOME\"\nln -s /bin/ksh bin/sh\nexport SHELL=\"$HOME/bin/sh\"";
    script.replacen("cd \"$HOME\"", own_shell, 1)
}

#[test]
fn an_sh_whose_prompt_runs_no_command_is_a_plain_terminal_without_a_word() {
    let tester = Linux::with_changed_script(SH, with_ksh_as_sh).start();
    tester.enter("echo $((40 + 2)) from sh");
    tester.wait_for_output("42 from sh");
    assert_eq!(real_command_line(&tester), Some(CommandLineKind::Plain));
    assert_eq!(private_folders(&tester), 0);
    let output = tester.output();
    assert!(!output.to_lowercase().contains("omegaterm"), "{output}");
}

fn with_a_shell_that_asks_for_the_cursor(script: String) -> String {
    let own_shell = format!(
        "cd \"$HOME\"\ncat >bin/ash <<'END_OF_FILE'\n{SHELL_THAT_ASKS_FOR_THE_CURSOR}END_OF_FILE\n\
         cat >asks-for-the-cursor.py <<'END_OF_FILE'\n{ASKS_FOR_THE_CURSOR}END_OF_FILE\n\
         chmod +x bin/ash\nexport SHELL=\"$HOME/bin/ash\""
    );
    script.replacen("cd \"$HOME\"", &own_shell, 1)
}

#[test]
fn an_answer_about_the_cursor_never_ends_up_in_a_command() {
    let linux = Linux::with_changed_script(DASH, with_a_shell_that_asks_for_the_cursor);
    let tester = linux.waiting();
    for _ in 0..2 {
        tester.run("echo one\ncat >typed <<END\ntext\nEND");
        type_and_press_tab(&tester, "cat plai");
        tester.wait_for_typed("cat plain");
        tester.press_control('u');
    }
    tester.enter("cat >typed");
    tester.wait_until("the command runs", |tester| tester.activity().is_running());
    tester.press_control('d');
    tester.wait_until("every command has finished", |tester| {
        tester.finished_commands().len() == 3
    });
    tester.wait_for_command_line();
    let finished = tester.finished_commands();
    assert!(
        finished
            .iter()
            .all(|command| command.exit_status == ExitStatus::SUCCESS)
    );
    let typed = fs::read_to_string(tester.home.join("linux/typed")).unwrap();
    assert_eq!(typed, "");
    assert_eq!(count_of_rows(&tester, "one"), 2);
    assert!(linux.recorded().contains(QUESTION_ABOUT_THE_CURSOR));
}
