mod sh_commands;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use omegaterm_engine::command_line::session::{PaneInput, SessionOptions};
use omegaterm_engine::contract::activity::{ExitStatus, PaneActivity};
use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::input::NamedKey;
use omegaterm_engine::contract::requests::PaneRequest;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::{CommandLineKind, ShellId};
use omegaterm_engine::contract::snapshot::{GridPoint, Link, LinkTarget, TextArea};
use omegaterm_engine::contract::worktrees::RefusalReason;
use omegaterm_engine::folders::{BundledFolders, PersonalFolders};
use tempfile::TempDir;

use super::pane_tester::{PaneTester, usual_settings};
use super::project_names::{latest_branch, wait_for_project, write_repository};
use super::stand_in::{self, RecordedOutput, StandIn};
use crate::real_repository::{change_first_file_and_keep_its_size, create_repository, git};
use crate::scripts_to_run::write_program;

const BASH: &str = "/bin/bash";
const ZSH: &str = "/bin/zsh";
pub const SH: &str = "/bin/sh";
pub const DASH: &str = "/bin/dash";
const SHELLS_WITHOUT_THEIR_OWN_PROMPT: [&str; 3] = [BASH, SH, DASH];
const IS_NEWER_THAN_BASH_3: &str = "((BASH_VERSINFO[0] > 3))";
const START_FILES: [&str; 3] = [".bash_profile", ".zshrc", ".profile"];
const SHORT_PATIENCE: Duration = Duration::from_millis(250);
const LONG_PATIENCE: Duration = Duration::from_secs(60);
const LONGEST_PART: usize = 4096;
const MENTIONS_THAT_KEEP_THE_HOOK_BUSY: usize = 50;
const LONGEST_START: Duration = Duration::from_millis(300);
const START_FILE: &str = "
alias far-alias='echo from far away'
PATH=$HOME/bin:/bin
PS1='far> '
";
const LINUX: &str = r#"#!/bin/sh
for start_script; do :; done
export HOME="${0%/*}/linux" SHELL='LOGIN_SHELL' LANG=en_US.UTF-8
export TMPDIR="$HOME/tmp" PATH=/usr/bin:/bin:/usr/sbin:/sbin
cd "$HOME"
case $* in
    *--exec*) exec 'RECEIVING_SHELL' -c "exec sh -c '$start_script'" ;;
esac
"#;
const LINUX_WITHOUT_HOOKS: &str = "#!/bin/sh
case $* in *--exec*) echo no script here; exit 1;; esac
echo \"started with $*\"
exec /bin/bash --norc --noprofile -i
";
const NAMES_ITS_USER: &str = r#"
printf '#!/bin/sh\necho linus\n' >"$HOME/bin/id"
/bin/chmod +x "$HOME/bin/id"
PATH=$HOME/bin:$PATH
cd "$HOME"
"#;
const SCRIPTED_GIT: &str = r#"#!/bin/sh
echo "$*" >>"$HOME/git-calls"
cat "$HOME/git-status"
"#;
const STATUS_WITH_EVERYTHING: &str = "# branch.oid 0123
# branch.head main
# branch.upstream origin/main
# branch.ab +2 -1
1 .M N... 100644 100644 100644 0123 0123 a file
? new file
";
const CLEAN_STATUS: &str = "# branch.oid 0123\n# branch.head main\n";
const CLEAR: &str = r"printf '\033[H\033[2J'";
const EARLY_TEXT: &str = r"early=echo\ early-one${newline}echo\ early-two$received;";
const NAMES_THE_FATE_OF_THE_START_SCRIPT: &str = concat!(
    "case $(/bin/ps -ww -o command= -p $PPID) in ",
    "*omegaterm-begin*) echo kept ;; *) echo replaced ;; esac",
);
pub const READY_WITHOUT_LINE_FEED: &str = concat!(
    r#"omegaterm_answer_without_line_feed() { bind '"\C-m": accept-line'; "#,
    r#"omegaterm_report_at_prompt; omegaterm_tell listening; }; "#,
    r#"bind -x '"\C-m": omegaterm_answer_without_line_feed'"#,
);

macro_rules! checks_that_depend_on_the_shell {
    ($shells:expr) => {
        shell_checks! {
            $shells =>
            commands_run_once_and_report_their_exit_status,
            names_of_the_other_side_are_commands,
            an_unfinished_command_goes_on_in_the_command_line,
            tab_completes_files_and_folders,
            the_shells_own_prompt_is_shown_from_the_start,
            the_shell_replaces_the_start_script,
            nothing_is_left_behind_after_exit,
            printed_messages_change_nothing,
            strict_shell_options_do_no_harm,
            a_repository_that_names_a_program_shows_no_changes,
        }
    };
}

mod in_bash {
    use crate::shell_checks::shell_checks;

    shell_checks! {
        [super::BASH] =>
        commands_run_once_and_report_their_exit_status,
        names_of_the_other_side_are_commands,
        an_unfinished_command_goes_on_in_the_command_line,
        tab_completes_files_and_folders,
        tab_completes_files_programs_and_git_in_any_letter_case,
        tab_completes_programs_and_git,
        tab_offers_nothing_of_this_computer,
        folder_project_and_branch_follow_the_shell,
        the_shells_own_prompt_is_shown_from_the_start,
        the_shells_own_prompt_can_be_switched_while_the_pane_is_open,
        the_shell_replaces_the_start_script,
        nothing_is_left_behind_after_exit,
        nothing_is_left_behind_after_the_pane_was_closed,
        printed_messages_change_nothing,
        text_typed_during_the_start_arrives_once_and_in_order,
        text_that_the_start_script_caught_arrives_first,
        output_is_shown_when_a_question_is_never_answered,
        a_changed_setting_types_nothing_into_a_program,
        a_missing_start_folder_leads_to_the_home_folder,
        a_linux_folder_with_an_odd_name_is_found_again,
        strict_shell_options_do_no_harm,
        output_that_comes_during_a_question_is_not_lost,
        a_command_submitted_during_a_question_runs_after_the_answer,
        names_come_in_small_parts_and_only_when_they_changed,
        a_shell_that_was_stopped_starts_again_with_its_command_line,
        changes_of_a_repository_are_shown,
        a_slow_repository_is_asked_only_once,
        a_repository_that_names_a_program_shows_no_changes,
        a_folder_that_git_takes_for_a_repository_is_checked_too,
        git_does_not_look_above_the_checked_repository,
    }
}

mod in_zsh {
    use crate::shell_checks::shell_checks;

    checks_that_depend_on_the_shell!([super::ZSH]);

    shell_checks! {
        [super::ZSH] =>
        tab_completes_files_programs_and_git_in_any_letter_case,
    }
}

mod in_dash {
    use crate::shell_checks::shell_checks;

    checks_that_depend_on_the_shell!([super::DASH]);
}

mod in_newer_bash {
    use crate::shell_checks::shell_checks;

    checks_that_depend_on_the_shell!(super::newer_bash());
}

mod in_sh {
    use crate::shell_checks::shell_checks;

    shell_checks! {
        [super::SH] =>
        commands_run_once_and_report_their_exit_status,
        the_shell_replaces_the_start_script,
    }
}

pub fn newer_bash() -> Option<String> {
    let folders = env::var_os("PATH").unwrap_or_default();
    let newer_bash = env::split_paths(&folders)
        .map(|folder| folder.join("bash"))
        .find(|bash| is_newer_bash(bash));
    if newer_bash.is_none() {
        println!("left out: this computer has no newer bash");
    }
    newer_bash.map(|bash| bash.to_string_lossy().into_owned())
}

fn is_newer_bash(bash: &Path) -> bool {
    let answer = Command::new(bash)
        .args(["-c", IS_NEWER_THAN_BASH_3])
        .status();
    answer.is_ok_and(|answer| answer.success())
}

#[derive(Clone)]
struct Linux {
    login_shell: String,
    receiving_shell: String,
    distribution: &'static str,
    settings: Settings,
    start_folder: PathBuf,
    patience: Option<Duration>,
    patience_for_changes: Duration,
    changed_script: fn(String) -> String,
    record: RecordedOutput,
}

impl Linux {
    fn with(login_shell: &str) -> Self {
        Self {
            login_shell: login_shell.into(),
            receiving_shell: "/bin/sh".into(),
            distribution: "Ubuntu",
            settings: usual_settings(),
            start_folder: r"C:\Users\me".into(),
            patience: None,
            patience_for_changes: LONG_PATIENCE,
            changed_script: |script| script,
            record: RecordedOutput::default(),
        }
    }

    fn with_changed_script(login_shell: &str, change: fn(String) -> String) -> Self {
        Self {
            changed_script: change,
            ..Self::with(login_shell)
        }
    }

    fn start(&self) -> PaneTester {
        self.start_in(TempDir::new().unwrap())
    }

    fn start_in(&self, files: TempDir) -> PaneTester {
        let script = LINUX
            .replace("LOGIN_SHELL", &self.login_shell)
            .replace("RECEIVING_SHELL", &self.receiving_shell);
        let script = (self.changed_script)(script);
        let stand_in = StandIn {
            settings: self.settings.clone(),
            start_folder: Some(self.start_folder.clone()),
            patience: self.patience,
            patience_for_changes: self.patience_for_changes,
            record: Arc::clone(&self.record),
            prepare_home: prepare_linux,
            ..StandIn::of(ShellId::Wsl(self.distribution.into()), &script)
        };
        stand_in::start_in(files, stand_in)
    }

    fn recorded(&self) -> String {
        String::from_utf8_lossy(&self.record.lock().unwrap()).into_owned()
    }

    fn waiting(&self) -> PaneTester {
        let tester = self.start();
        tester.wait_for_command_line();
        tester
    }
}

fn prepare_linux(home: &Path) {
    let linux = home.join("linux");
    for folder in ["bin", "tmp", "some folder/inner", "it's a folder"] {
        fs::create_dir_all(linux.join(folder)).unwrap();
    }
    for file in START_FILES {
        fs::write(linux.join(file), START_FILE).unwrap();
    }
    for file in ["some file", ".hidden-file", "plain"] {
        fs::write(linux.join(file), "").unwrap();
    }
    let program = linux.join("bin/far-program");
    write_program(&program, "#!/bin/sh\necho far\n");
}

fn waiting_in(login_shell: &str) -> PaneTester {
    Linux::with(login_shell).waiting()
}

fn shows_its_own_prompt(login_shell: &str) -> bool {
    !SHELLS_WITHOUT_THEIR_OWN_PROMPT.contains(&login_shell)
}

fn with_shell_prompt() -> Settings {
    let mut settings = usual_settings();
    settings.general.shell_prompt = true;
    settings
}

pub fn shown_folder(tester: &PaneTester) -> Option<String> {
    let events = tester.pane_events().into_iter().rev();
    let mut changes = events.filter_map(|event| match event {
        PaneEvent::ShownFolderChanged(folder) => Some(folder),
        _ => None,
    });
    changes.next().flatten().map(|folder| folder.to_string())
}

pub fn reported_folder(tester: &PaneTester) -> Option<PathBuf> {
    let events = tester.pane_events().into_iter().rev();
    let mut changes = events.filter_map(|event| match event {
        PaneEvent::FolderChanged(folder) => Some(folder),
        _ => None,
    });
    changes.next()
}

pub fn real_command_line(tester: &PaneTester) -> Option<CommandLineKind> {
    let events = tester.pane_events().into_iter();
    let mut changes = events.filter_map(|event| match event {
        PaneEvent::CommandLineChanged(kind) => Some(kind),
        _ => None,
    });
    changes.next_back()
}

fn private_folders(tester: &PaneTester) -> usize {
    fs::read_dir(tester.home.join("linux/tmp")).unwrap().count()
}

pub fn type_and_press_tab(tester: &PaneTester, text: &str) {
    tester.wait_for_command_line();
    tester.press_control('u');
    tester.ask_text(text);
    tester.wait_for_typed(text);
    tester.press_named(NamedKey::Tab);
}

pub fn offered(tester: &PaneTester) -> Vec<String> {
    let entries = tester.completions().entries.into_iter();
    entries.map(|entry| entry.text).collect()
}

fn commands_run_once_and_report_their_exit_status(login_shell: &str) {
    let tester = waiting_in(login_shell);
    assert!(tester.command_line().starts_with('~'));
    let finished = tester.run("echo one; far-alias");
    assert_eq!(finished.exit_status, ExitStatus::SUCCESS);
    tester.run("for n in 1 2; do\n\techo \"line $n\"\ndone");
    let failed = tester.run("(exit 7)");
    assert_eq!(failed.exit_status, ExitStatus(7));
    assert!(tester.command_line().contains("exit 7"));
    let output = tester.output();
    assert!(
        output.contains("far-alias\none\nfrom far away\n"),
        "{output}"
    );
    assert!(
        output.contains("done\nline 1\nline 2\n~\n❯ (exit 7)\n"),
        "{output}"
    );
    assert_eq!(tester.finished_commands().len(), 3);
}

fn names_of_the_other_side_are_commands(login_shell: &str) {
    let tester = waiting_in(login_shell);
    for name in ["far-alias", "far-program"] {
        tester.ask_text(name);
        tester.wait_until(&format!("{name} is a known command"), |tester| {
            tester.has_command_line_colour(name, "fish_color_command")
        });
        tester.press_control('u');
    }
    tester.ask_text("cargo");
    tester.wait_until("a program of this computer is unknown", |tester| {
        tester.has_command_line_colour("cargo", "fish_color_error")
    });
}

fn an_unfinished_command_goes_on_in_the_command_line(login_shell: &str) {
    let tester = waiting_in(login_shell);
    tester.enter("echo \"first");
    tester.wait_until("a line is added", |tester| tester.command_line_rows() == 3);
    assert_eq!(tester.activity(), PaneActivity::WaitingForCommand);
    tester.enter("second\"");
    tester.wait_for_output("\nfirst\nsecond\n");
    tester.wait_for_command_line();
    let finished = tester.finished_commands();
    assert_eq!(finished.len(), 1);
    assert_eq!(finished[0].text.as_deref(), Some("echo \"first\nsecond\""));
}

fn tab_completes_files_and_folders(login_shell: &str) {
    let tester = waiting_in(login_shell);
    type_and_press_tab(&tester, "cat some");
    tester.wait_until("both are offered", |tester| {
        offered(tester) == [r"some\ file", r"some\ folder/"]
    });
    type_and_press_tab(&tester, "cat 'it");
    tester.wait_for_typed(r"cat 'it'\''s a folder/");
    type_and_press_tab(&tester, "cat ~/some\\ folder/i");
    tester.wait_for_typed(r"cat ~/some\ folder/inner/");
    type_and_press_tab(&tester, "cat .hid");
    tester.wait_for_typed("cat .hidden-file");
    type_and_press_tab(&tester, "cat plai");
    tester.wait_for_typed("cat plain");
    tester.press_named(NamedKey::Enter);
    tester.wait_until("the file was found", |tester| {
        tester.finished_commands().len() == 1
    });
    let finished = tester.finished_commands();
    assert_eq!(finished[0].exit_status, ExitStatus::SUCCESS);
}

fn tab_completes_programs_and_git(login_shell: &str) {
    let tester = waiting_in(login_shell);
    tester.ask_text("far-program");
    tester.wait_until("the programs are known", |tester| {
        tester.has_command_line_colour("far-program", "fish_color_command")
    });
    type_and_press_tab(&tester, "far-");
    tester.wait_until("alias and program are offered", |tester| {
        offered(tester) == ["far-alias", "far-program"]
    });
    type_and_press_tab(&tester, "git sta");
    tester.wait_until("git's commands are offered", |tester| {
        offered(tester) == ["stage", "stash", "status"]
    });
}

fn tab_completes_files_programs_and_git_in_any_letter_case(login_shell: &str) {
    let tester = waiting_in(login_shell);
    type_and_press_tab(&tester, "cat PLAI");
    tester.wait_for_typed("cat plain");
    type_and_press_tab(&tester, "cat ~/some\\ folder/IN");
    tester.wait_for_typed(r"cat ~/some\ folder/inner/");
    type_and_press_tab(&tester, "FAR-AL");
    tester.wait_for_typed("far-alias");
    type_and_press_tab(&tester, "git CHECKO");
    tester.wait_for_typed("git checkout");
}

fn tab_offers_nothing_of_this_computer(login_shell: &str) {
    let tester = waiting_in(login_shell);
    write_repository(&tester.home, "local-branch");
    for text in ["cat stand", "git switch local", "cat Carg"] {
        type_and_press_tab(&tester, text);
        tester.wait_until_quiet();
        assert_eq!(offered(&tester), Vec::<String>::new(), "{text}");
        assert!(tester.command_line().contains(&format!("\n❯ {text}\n")));
    }
}

fn folder_project_and_branch_follow_the_shell(login_shell: &str) {
    let tester = waiting_in(login_shell);
    let shop = tester.home.join("linux/shop");
    fs::create_dir_all(shop.join("src")).unwrap();
    write_repository(&shop, "feature/one");
    wait_for_project(&tester, "~");
    assert_eq!(shown_folder(&tester).as_deref(), Some("~"));

    tester.run("cd shop/src");
    wait_for_project(&tester, "shop");
    assert_eq!(latest_branch(&tester).as_deref(), Some("feature/one"));
    assert_eq!(shown_folder(&tester).as_deref(), Some("~/shop/src"));
    assert_eq!(reported_folder(&tester), Some(shop.join("src")));
    assert!(tester.command_line().starts_with("~/shop/src feature/one"));

    let commit = "0123456789abcdef0123456789abcdef01234567\n";
    fs::write(shop.join(".git/HEAD"), commit).unwrap();
    tester.run("true");
    assert_eq!(latest_branch(&tester).as_deref(), Some("0123456"));

    let worktree = tester.home.join("linux/other-work");
    fs::create_dir(&worktree).unwrap();
    fs::write(worktree.join(".git"), "gitdir: ../shop/.git\n").unwrap();
    fs::write(shop.join(".git/HEAD"), "ref: refs/heads/two\n").unwrap();
    tester.run("cd ~/other-work");
    wait_for_project(&tester, "other-work");
    assert_eq!(latest_branch(&tester).as_deref(), Some("two"));

    tester.run("cd /usr");
    wait_for_project(&tester, "usr");
    assert_eq!(latest_branch(&tester), None);
    assert_eq!(shown_folder(&tester).as_deref(), Some("/usr"));
}

fn the_shells_own_prompt_is_shown_from_the_start(login_shell: &str) {
    if !shows_its_own_prompt(login_shell) {
        return;
    }
    let tester = Linux {
        settings: with_shell_prompt(),
        ..Linux::with(login_shell)
    }
    .waiting();
    assert!(tester.command_line().starts_with("far>"));
}

fn the_shells_own_prompt_can_be_switched_while_the_pane_is_open(login_shell: &str) {
    let shows_own_prompt = shows_its_own_prompt(login_shell);
    let tester = waiting_in(login_shell);
    let use_settings = |settings: &Settings| {
        tester.tell_session(PaneInput::UseOptions(SessionOptions::new(settings, None)));
    };
    use_settings(&with_shell_prompt());
    tester.run("true");
    assert_eq!(tester.command_line().starts_with("far>"), shows_own_prompt);
    use_settings(&usual_settings());
    tester.run("true");
    tester.run("true");
    assert!(tester.command_line().starts_with('~'));
}

fn the_shell_replaces_the_start_script(login_shell: &str) {
    let tester = waiting_in(login_shell);
    tester.run(NAMES_THE_FATE_OF_THE_START_SCRIPT);
    let output = tester.output();
    assert!(output.ends_with("\nreplaced\n"), "{output}");
}

fn nothing_is_left_behind_after_exit(login_shell: &str) {
    let tester = waiting_in(login_shell);
    assert_eq!(private_folders(&tester), 1);
    tester.enter("exit");
    tester.wait_until("the pane is closed", |tester| {
        tester.pane_events().contains(&PaneEvent::Closed)
    });
    assert_eq!(private_folders(&tester), 0);
}

fn nothing_is_left_behind_after_the_pane_was_closed(login_shell: &str) {
    let tester = waiting_in(login_shell);
    tester.enter("sleep 20");
    tester.wait_until("the command runs", |tester| tester.activity().is_running());
    tester.tell_session(PaneInput::Close);
    tester.wait_until("the pane is closed", |tester| {
        tester.pane_events().contains(&PaneEvent::Closed)
    });
    assert_eq!(private_folders(&tester), 0);
}

fn printed_messages_change_nothing(login_shell: &str) {
    let linux = Linux::with(login_shell);
    let tester = linux.waiting();
    let recorded = linux.recorded();
    let first_message = recorded.split_inclusive('\x07').next().unwrap();
    assert!(first_message.contains(";there;"), "{first_message}");
    let number = first_message.split(';').nth(1).unwrap();
    let faked = format!(
        "{first_message}\x1b]9278;{number};ready;0;/usr;\x07\x1b]9278;;ready;0;/usr;\x07after\n"
    );
    fs::write(tester.home.join("linux/faked"), faked).unwrap();

    let finished = tester.run("cat ~/faked");

    assert_eq!(finished.exit_status, ExitStatus::SUCCESS);
    assert!(tester.output().contains("\nafter\n"));
    assert_ne!(shown_folder(&tester).as_deref(), Some("/usr"));
    tester.run("echo still works");
    assert!(tester.output().contains("\nstill works\n"));
}

fn wait_for_two_answers(tester: &PaneTester, answers: [&str; 2]) {
    tester.wait_until("both commands have run", |tester| {
        let output = tester.output();
        answers
            .iter()
            .all(|answer| output.lines().any(|row| row == *answer))
    });
    tester.wait_for_command_line();
    let output = tester.output();
    let position = |answer: &str| output.find(&format!("\n{answer}\n")).unwrap();
    assert!(position(answers[0]) < position(answers[1]), "{output}");
    for answer in answers {
        let count = output.lines().filter(|row| *row == answer).count();
        assert_eq!(count, 1, "{output}");
    }
}

fn text_typed_during_the_start_arrives_once_and_in_order(login_shell: &str) {
    let tester = Linux::with(login_shell).start();
    tester.enter("echo first");
    tester.enter("echo second");
    tester.ask_text("third");
    wait_for_two_answers(&tester, ["first", "second"]);
    assert_eq!(tester.output().matches("echo first").count(), 1);
}

fn text_that_the_start_script_caught_arrives_first(login_shell: &str) {
    let tester = Linux {
        changed_script: |script| {
            let changed = format!(
                "start_script=$(printf %s \"$start_script\" | sed 's/early=$received;/{}/')\ncase",
                EARLY_TEXT.replace('\\', r"\\")
            );
            script.replacen("case", &changed, 1)
        },
        ..Linux::with(login_shell)
    }
    .start();
    tester.press_named(NamedKey::Enter);
    wait_for_two_answers(&tester, ["early-one", "early-two"]);
}

fn output_is_shown_when_a_question_is_never_answered(login_shell: &str) {
    let tester = Linux {
        patience: Some(SHORT_PATIENCE),
        ..Linux::with(login_shell)
    }
    .waiting();
    tester.run("omegaterm_tell_files() { echo no answer; }");
    type_and_press_tab(&tester, "cat pla");
    tester.wait_for_output("no answer");
    assert_eq!(offered(&tester), Vec::<String>::new());
    tester.press_control('u');
    tester.run("echo still works");
    assert!(tester.output().contains("\nstill works\n"));
}

fn a_changed_setting_types_nothing_into_a_program(login_shell: &str) {
    let tester = waiting_in(login_shell);
    tester.enter("cat > typed; far-alias");
    tester.wait_until("the program is in front", PaneTester::is_program_in_front);
    let options = SessionOptions::new(&with_shell_prompt(), None);
    tester.tell_session(PaneInput::UseOptions(options));
    tester.wait_until_quiet();
    tester.press_control('d');
    tester.wait_for_output("from far away");
    let typed = fs::read_to_string(tester.home.join("linux/typed")).unwrap();
    assert_eq!(typed, "");
    tester.run("true");
    let shows_own_prompt = tester.command_line().starts_with("far>");
    assert_eq!(shows_own_prompt, shows_its_own_prompt(login_shell));
}

fn a_missing_start_folder_leads_to_the_home_folder(login_shell: &str) {
    let tester = Linux {
        start_folder: r"\home\nobody\gone".into(),
        ..Linux::with(login_shell)
    }
    .waiting();
    assert!(tester.command_line().starts_with('~'));
    assert_eq!(reported_folder(&tester), Some(tester.home.join("linux")));
}

fn a_linux_folder_with_an_odd_name_is_found_again(login_shell: &str) {
    let files = TempDir::new().unwrap();
    let odd_folder = fs::canonicalize(files.path()).unwrap().join("it's é");
    fs::create_dir(&odd_folder).unwrap();
    let tester = Linux {
        start_folder: odd_folder.clone(),
        ..Linux::with(login_shell)
    }
    .start_in(files);
    tester.wait_for_command_line();
    let folder = tester.run("pwd");
    assert_eq!(folder.exit_status, ExitStatus::SUCCESS);
    assert_eq!(tester.facts().place.project.as_deref(), Some("it's é"));
}

fn strict_shell_options_do_no_harm(login_shell: &str) {
    let tester = waiting_in(login_shell);
    for option in ["set -u", "set -e", "set -x"] {
        tester.run(option);
        type_and_press_tab(&tester, "cat plai");
        tester.wait_for_typed("cat plain");
        tester.press_control('u');
        tester.run("echo still works");
        let output = tester.output();
        assert!(output.contains("\nstill works\n"), "{option}\n{output}");
        tester.run(CLEAR);
        assert!(!output.contains("9278"), "{option}\n{output}");
    }
}

fn output_that_comes_during_a_question_is_not_lost(login_shell: &str) {
    let tester = waiting_in(login_shell);
    tester
        .run("omegaterm_tell_files() { echo said meanwhile; omegaterm_tell \"answer;$1;plain\"; }");
    type_and_press_tab(&tester, "cat plai");
    tester.wait_for_typed("cat plain");
    tester.wait_for_output("\nsaid meanwhile\n");
}

fn a_command_submitted_during_a_question_runs_after_the_answer(login_shell: &str) {
    let tester = waiting_in(login_shell);
    tester.run("omegaterm_tell_files() { sleep 0.2; omegaterm_tell \"answer;$1;plain\"; }");
    type_and_press_tab(&tester, "echo pla");
    tester.ask_text("yed");
    tester.wait_for_typed("echo played");
    tester.press_named(NamedKey::Enter);
    tester.ask_text("typed behind it");
    tester.wait_for_output("\nplayed\n");
    tester.wait_for_typed("typed behind it");
    let output = tester.output();
    assert_eq!(output.matches("\nplayed\n").count(), 1, "{output}");
}

struct ManyNames {
    command: &'static str,
    last_name: &'static str,
}

impl ManyNames {
    fn for_shell(login_shell: &str) -> Self {
        if login_shell == DASH {
            return Self {
                command: "n=0; while [ $n -lt 500 ]; do n=$((n + 1)); alias far_alias_$n=:; done",
                last_name: "far_alias_499",
            };
        }
        Self {
            command: "for n in {1..500}; do eval \"far_function_$n() { :; }\"; done",
            last_name: "far_function_499",
        }
    }
}

fn names_come_in_small_parts_and_only_when_they_changed(login_shell: &str) {
    let linux = Linux::with(login_shell);
    let tester = linux.waiting();
    let messages_about = |list: &str| {
        let start = format!(";names;{list};");
        let recorded = linux.recorded();
        let messages = recorded.split('\x07').filter(|text| text.contains(&start));
        messages.map(str::to_owned).collect::<Vec<_>>()
    };
    tester.run("true");
    let count_before = messages_about("commands").len();
    tester.run("true");
    assert_eq!(messages_about("commands").len(), count_before);

    let many = ManyNames::for_shell(login_shell);
    tester.run(many.command);
    tester.ask_text(many.last_name);
    tester.wait_until("the last name is known", |tester| {
        tester.has_command_line_colour(many.last_name, "fish_color_command")
    });
    let messages = messages_about("commands");
    assert!(messages.len() > count_before + 1);
    for message in messages {
        let start = message.rfind('\x1b').unwrap();
        assert!(message.len() - start <= LONGEST_PART, "{message}");
    }

    let programs_before = messages_about("programs").len();
    tester.press_control('u');
    tester.run("PATH=$PATH:$HOME/later-bin");
    tester.run("true");
    assert!(messages_about("programs").len() > programs_before);
}

fn a_shell_that_was_stopped_starts_again_with_its_command_line(login_shell: &str) {
    let tester = waiting_in(login_shell);
    tester.enter("kill -HUP $$");
    tester.wait_for_output("Press Enter to start it again.");
    assert_eq!(private_folders(&tester), 0);
    tester.press_named(NamedKey::Enter);
    let finished = tester.run("far-alias");
    assert_eq!(finished.exit_status, ExitStatus::SUCCESS);
    assert_eq!(tester.output().matches("\nfrom far away\n").count(), 1);
    assert_eq!(private_folders(&tester), 1);
}

#[test]
fn a_shell_without_hooks_that_follows_is_a_plain_terminal() {
    let tester = Linux::with("/bin/ksh").start();
    tester.enter("echo $((40 + 2)) from ksh");
    tester.wait_for_output("42 from ksh");
    assert_eq!(real_command_line(&tester), Some(CommandLineKind::Plain));
    assert!(tester.snapshot().command_line.is_none());
    assert_eq!(tester.output().matches("42 from ksh").count(), 1);
    assert_eq!(private_folders(&tester), 0);
    tester.enter("exit");
    tester.wait_until("the pane is closed", |tester| {
        tester.pane_events().contains(&PaneEvent::Closed)
    });
}

#[test]
fn a_start_that_fails_opens_a_plain_terminal_once() {
    let shell = ShellId::Wsl("Ubuntu".into());
    let tester = stand_in::start_program(shell, LINUX_WITHOUT_HOOKS);
    tester.enter("echo typed early");
    tester.wait_for_output("\ntyped early\n");
    let output = tester.output();
    assert_eq!(output.matches("no script here").count(), 1, "{output}");
    assert_eq!(
        output
            .matches("started with --distribution Ubuntu --cd")
            .count(),
        1
    );
    assert_eq!(real_command_line(&tester), Some(CommandLineKind::Plain));
    assert!(tester.snapshot().command_line.is_none());
}

#[test]
fn bash_ready_without_line_feed_finishes_empty_enter() {
    let tester = waiting_in(BASH);
    assert_eq!(
        tester.run(READY_WITHOUT_LINE_FEED).exit_status,
        ExitStatus::SUCCESS
    );
    let commands_before_enter = tester.finished_commands().len();

    tester.press_enter_and_wait_for_the_next_prompt();

    assert_eq!(tester.finished_commands().len(), commands_before_enter);
}

#[test]
fn a_command_that_is_never_confirmed_counts_as_running() {
    let tester = Linux {
        patience: Some(SHORT_PATIENCE),
        ..Linux::with(ZSH)
    }
    .waiting();
    tester.run("for keymap in emacs viins vicmd; do bindkey -M $keymap -r '^N'; done");
    tester.enter("echo lost");
    tester.wait_until("the command counts as running", |tester| {
        tester.activity().is_running()
    });
}

#[test]
fn text_typed_ahead_is_not_mixed_into_the_output_of_a_quick_command() {
    let tester = Linux::with(ZSH).start();
    let mentions_of_sudo = "sudo true ".repeat(MENTIONS_THAT_KEEP_THE_HOOK_BUSY);
    tester.enter(&format!("echo first; : {mentions_of_sudo}"));
    tester.ask_text("typed ahead");
    tester.wait_for_output("\nfirst\n");
}

#[test]
fn every_usual_shell_can_receive_the_start_command() {
    let fish = BundledFolders::of_current_program().unwrap().fish_program();
    let usual = [BASH, ZSH, "/bin/dash", "/bin/csh", "/bin/tcsh"].map(PathBuf::from);
    let testers: Vec<PaneTester> = usual
        .into_iter()
        .chain([fish])
        .map(|shell| Linux {
            receiving_shell: shell.to_string_lossy().into_owned(),
            ..Linux::with(ZSH)
        })
        .map(|linux| linux.start())
        .collect();
    for tester in testers {
        tester.run("far-alias");
        assert!(tester.output().contains("\nfrom far away\n"));
    }
}

const TRIED_STARTS: usize = 3;

#[test]
fn the_command_line_is_there_in_less_than_a_third_of_a_second() {
    let start_time_of = |shell| {
        let started = Instant::now();
        waiting_in(shell);
        started.elapsed()
    };
    for shell in [BASH, ZSH, SH, DASH] {
        let mut start_times = (0..TRIED_STARTS).map(|_| start_time_of(shell));
        let quick_start = start_times.find(|start_time| *start_time < LONGEST_START);
        println!("the command line of {shell} came after {quick_start:.0?}");
        assert!(quick_start.is_some(), "{shell} never started quickly");
    }
}

fn run_and_close(linux: &Linux, files: TempDir, command: &str) -> TempDir {
    let tester = linux.start_in(files);
    tester.run(command);
    tester.tell_session(PaneInput::Close);
    tester.wait_until("the pane is closed", |tester| {
        tester.pane_events().contains(&PaneEvent::Closed)
    });
    let PaneTester { _files: files, .. } = tester;
    files
}

fn in_distribution(distribution: &'static str) -> Linux {
    Linux {
        distribution,
        ..Linux::with(ZSH)
    }
}

pub fn histories_in(home: &Path) -> PathBuf {
    PersonalFolders::in_home(home).fish_data().join("fish")
}

#[test]
fn each_distribution_has_a_history_of_its_own() {
    let files = TempDir::new().unwrap();
    let files = run_and_close(&in_distribution("Ubuntu"), files, "echo in-ubuntu");
    let files = run_and_close(&in_distribution("Debian"), files, "echo in-debian");

    let histories = histories_in(files.path());
    let history_of = |name: &str| fs::read_to_string(histories.join(name)).unwrap();
    let ubuntu = history_of("wsl__55buntu_history");
    let debian = history_of("wsl__44ebian_history");
    assert!(ubuntu.contains("in-ubuntu") && !ubuntu.contains("in-debian"));
    assert!(debian.contains("in-debian") && !debian.contains("in-ubuntu"));
    assert!(!histories.join("fish_history").exists());
}

#[test]
fn a_distribution_offers_its_own_history_and_not_the_one_of_this_computer() {
    let files = TempDir::new().unwrap();
    let histories = histories_in(files.path());
    fs::create_dir_all(&histories).unwrap();
    let entry = |command: &str, time: u32| format!("- cmd: {command}\n  when: {time}\n");
    let own = entry("echo in-ubuntu", 1_700_000_000);
    let local = entry("echo in-this-computer", 1_700_000_001);
    fs::write(histories.join("wsl__55buntu_history"), own).unwrap();
    fs::write(histories.join("fish_history"), local).unwrap();

    let tester = in_distribution("Ubuntu").start_in(files);
    tester.wait_for_command_line();
    tester.ask_text("echo in-");
    tester.wait_for_typed("echo in-ubuntu");
}

pub fn link_at(tester: &PaneTester, text: &str) -> Option<Link> {
    let output = tester.output();
    let row = output
        .lines()
        .position(|row| row.starts_with(text))
        .unwrap();
    let links = |tester: &PaneTester| -> Vec<Option<Link>> {
        let events = tester.pane_events().into_iter();
        events
            .filter_map(|event| match event {
                PaneEvent::LinkFound(link) => Some(link),
                _ => None,
            })
            .collect()
    };
    let answered_before = links(tester).len();
    tester.ask(PaneRequest::FindLink(GridPoint {
        area: TextArea::Output,
        visible_row: row,
        column: 1,
    }));
    tester.wait_until("the link is answered", |tester| {
        links(tester).len() > answered_before
    });
    links(tester).pop().unwrap()
}

#[test]
fn output_from_elsewhere_has_web_addresses_but_no_files_of_this_computer() {
    let tester = waiting_in(ZSH);
    tester.run("echo /etc/hosts; echo file:///etc/hosts; echo https://example.com");
    let address = LinkTarget::Address("https://example.com".into());
    assert_eq!(link_at(&tester, "https:").unwrap().target, address);
    assert_eq!(link_at(&tester, "/etc/hosts"), None);
    assert_eq!(link_at(&tester, "file:"), None);
}

#[test]
fn a_distribution_shows_its_own_user_and_only_when_wanted() {
    let with_user = |script: String| script.replace("\ncd \"$HOME\"\n", NAMES_ITS_USER);
    let tester = Linux {
        settings: Settings::default(),
        ..Linux::with_changed_script(BASH, with_user)
    }
    .waiting();
    assert!(tester.command_line().starts_with("linus ~\n❯"));
    assert!(tester.has_command_line_colour("linus", "quiet_text"));

    let options = SessionOptions::new(&usual_settings(), None);
    tester.tell_session(PaneInput::UseOptions(options));
    tester.wait_until("the name is hidden", |tester| {
        tester.command_line().starts_with("~\n❯")
    });
}

fn waiting_beside_a_repository(linux: &Linux) -> PaneTester {
    let tester = linux.waiting();
    let linux = tester.home.join("linux");
    let git = linux.join("bin/git");
    write_program(&git, SCRIPTED_GIT);
    fs::write(linux.join("git-status"), STATUS_WITH_EVERYTHING).unwrap();
    write_repository(&linux.join("shop"), "main");
    tester
}

fn wait_for_prompt(tester: &PaneTester, prompt: &str) {
    tester.wait_until(&format!("the prompt is {prompt:?}"), |tester| {
        tester.command_line().starts_with(prompt)
    });
}

fn calls_of_git(tester: &PaneTester) -> Vec<String> {
    let calls = fs::read_to_string(tester.home.join("linux/git-calls"));
    calls.unwrap_or_default().lines().map(Into::into).collect()
}

fn changes_of_a_repository_are_shown(login_shell: &str) {
    let tester = waiting_beside_a_repository(&Linux::with(login_shell));
    tester.run("true");
    assert!(calls_of_git(&tester).is_empty());
    tester.run("cd shop");
    wait_for_prompt(&tester, "~/shop main* ↑2 ↓1\n❯");
    assert!(calls_of_git(&tester)[0].starts_with("--no-optional-locks -c core.fsmonitor=false"));

    let status = tester.home.join("linux/git-status");
    fs::write(&status, CLEAN_STATUS).unwrap();
    tester.run("true");
    wait_for_prompt(&tester, "~/shop main\n❯");
    fs::write(&status, STATUS_WITH_EVERYTHING).unwrap();
    tester.run("true");
    wait_for_prompt(&tester, "~/shop main* ↑2 ↓1\n❯");
    fs::write(&status, "").unwrap();
    tester.run("true");
    wait_for_prompt(&tester, "~/shop main\n❯");
    let failed = tester.run("(exit 7)");
    assert_eq!(failed.exit_status, ExitStatus(7));
}

fn waiting_with_every_system_program(login_shell: &str) -> PaneTester {
    let tester = waiting_in(login_shell);
    tester.run("PATH=$PATH:/usr/bin");
    tester
}

fn set_a_filter_that_leaves_a_mark(repository: &Path, mark: &Path) {
    let filter = format!("touch '{}'; cat", mark.display());
    git(repository, &["config", "filter.marking.clean", &filter]);
    fs::write(repository.join(".gitattributes"), "* filter=marking\n").unwrap();
    change_first_file_and_keep_its_size(repository);
}

fn is_told_of_a_program_in(tester: &PaneTester, folder: &Path) -> bool {
    tester.pane_events().iter().any(|event| {
        matches!(
            event,
            PaneEvent::RepositoryRefused(Some(refused))
                if refused.reason == RefusalReason::NamesAProgram
                    && refused.folder.ends_with(folder)
        )
    })
}

fn a_repository_that_names_a_program_shows_no_changes(login_shell: &str) {
    let tester = waiting_with_every_system_program(login_shell);
    let linux = tester.home.join("linux");
    let mark = linux.join("filter-was-started");
    let ordinary = linux.join("plain shop");
    create_repository(&ordinary);
    change_first_file_and_keep_its_size(&ordinary);
    let prepared = linux.join("my shop");
    create_repository(&prepared);
    set_a_filter_that_leaves_a_mark(&prepared, &mark);

    tester.run("cd 'plain shop'");
    wait_for_prompt(&tester, "~/plain shop main*");
    tester.run("cd '../my shop'");
    tester.wait_until("the refusal has arrived", |tester| {
        is_told_of_a_program_in(tester, Path::new("my shop"))
    });

    assert!(!mark.exists());
}

fn a_folder_that_git_takes_for_a_repository_is_checked_too(login_shell: &str) {
    let tester = waiting_with_every_system_program(login_shell);
    let linux = tester.home.join("linux");
    let mark = linux.join("filter-was-started");
    let shop = linux.join("shop");
    create_repository(&shop);
    set_a_filter_that_leaves_a_mark(&shop, &mark);
    let folder_text = shop.to_string_lossy();
    git(&shop, &["config", "core.worktree", &folder_text]);
    for entry in fs::read_dir(shop.join(".git")).unwrap() {
        let entry = entry.unwrap();
        fs::rename(entry.path(), shop.join(entry.file_name())).unwrap();
    }
    write_repository(&shop, "main");

    tester.run("cd shop");
    tester.wait_until("the refusal has arrived", |tester| {
        is_told_of_a_program_in(tester, Path::new("shop"))
    });

    assert!(!mark.exists());
}

fn git_does_not_look_above_the_checked_repository(login_shell: &str) {
    let tester = waiting_with_every_system_program(login_shell);
    let linux = tester.home.join("linux");
    let mark = linux.join("filter-was-started");
    let above = linux.join("above");
    create_repository(&above);
    set_a_filter_that_leaves_a_mark(&above, &mark);
    write_repository(&above.join("inner"), "inner-branch");

    tester.run("cd above/inner");
    wait_for_prompt(&tester, "~/above/inner inner-branch\n");
    tester.run("true");
    tester.wait_until_quiet();

    assert!(!mark.exists());
}

fn a_slow_repository_is_asked_only_once(login_shell: &str) {
    let tester = waiting_beside_a_repository(&Linux {
        patience_for_changes: Duration::ZERO,
        ..Linux::with(login_shell)
    });
    tester.run("cd shop");
    wait_for_prompt(&tester, "~/shop main* ↑2 ↓1\n❯");
    tester.run("true");
    wait_for_prompt(&tester, "~/shop main\n❯");
    tester.run("true");
    tester.wait_until_quiet();
    assert_eq!(calls_of_git(&tester).len(), 1);
}
