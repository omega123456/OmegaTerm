use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use omegaterm_engine::command_line::session::{PaneInput, SessionOptions};
use omegaterm_engine::contract::activity::{ExitStatus, PaneActivity};
use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::input::NamedKey;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::contract::snapshot::LinkTarget;

use super::pane_tester::{PaneTester, usual_settings};
use super::project_names::{latest_branch, wait_for_project, write_repository};
use super::remote_shells::{
    DASH, histories_in, link_at, newer_bash, offered, reported_folder, shown_folder,
    type_and_press_tab,
};
use super::ssh_sessions::{last_status, wait_for_plain_prompt, wait_until_coloured};
use super::ssh_stand_in::{self, Server, add_server, server_home, wait_for_server};
use super::stand_in::{self, RecordedOutput, StandIn};
use super::user_stand_ins::{
    TidyTester, User, add_user, calls, choose, home_of, install, noted_start_folders,
    private_folders_of, start_folders, write_start_files,
};
use crate::scripts_to_run::write_program;

const BASH: &str = "/bin/bash";
const ZSH: &str = "/bin/zsh";
const KSH: &str = "/bin/ksh";
const TRIED_STARTS: usize = 3;
const LONGEST_START: Duration = Duration::from_millis(300);
const PASSWORD: &str = "open sesame";
const PASSWORD_QUESTION: &str = "password for me:";
const REFUSAL: &str = "bob can't run omegaTerm's command line. Starting the shell again without it. \
                       You may have to type the password again.";
const UNSUPPORTED: &str = "This shell is neither bash, zsh nor sh";
const PATIENT: &str = "#!/bin/sh\necho patient waits\nread answer\nexit 6\n";
const CLEAR: &str = r"printf '\033[H\033[2J'";
const FAILS: &str = "#!/bin/sh\nexit 1\n";
const NOT_REALLY_SH: &str = "#!/bin/sh\nexec /bin/ksh \"$@\"\n";

macro_rules! checks_that_depend_on_the_shell {
    ($shells:expr) => {
        shell_checks! {
            $shells =>
            sudo_with_its_own_options_brings_the_command_line,
            su_brings_the_command_line,
            after_exit_everything_belongs_to_the_earlier_user_again,
            a_suspended_shell_returns,
            control_c_at_the_password_leaves_nothing_behind,
            nothing_is_left_behind_after_exit,
            another_user_can_not_speak_for_the_earlier_one,
            strict_shell_options_do_no_harm,
        }
    };
}

mod from_zsh {
    use crate::shell_checks::shell_checks;

    shell_checks! {
        [super::ZSH] =>
        sudo_with_its_own_options_brings_the_command_line,
        sudo_for_a_named_user_brings_the_command_line,
        sudo_su_brings_the_command_line,
        sudo_keeps_its_options_for_the_environment,
        sudo_with_a_named_shell_brings_the_command_line,
        su_brings_the_command_line,
        su_without_session_command_brings_the_command_line,
        prompt_project_names_and_tab_belong_to_the_other_user,
        after_exit_everything_belongs_to_the_earlier_user_again,
        another_user_shares_the_history_of_this_computer,
        a_command_after_sudo_belongs_to_the_earlier_user,
        the_shell_loads_the_files_of_its_kind_of_start,
        a_wrong_password_leads_to_one_call,
        a_password_is_asked_once_where_sudo_remembers_it,
        an_exact_rule_runs_the_command_as_typed,
        a_sudo_that_forgets_the_password_asks_twice_only_once,
        a_start_script_that_can_not_run_is_replaced_and_remembered,
        a_user_without_a_private_folder_gets_a_plain_shell,
        typed_text_is_shown_in_a_plain_shell_after_a_refused_start,
        a_su_that_takes_the_terminal_away_is_replaced,
        a_suspended_shell_returns,
        a_call_stopped_at_the_password_goes_on,
        sudo_su_stopped_at_the_first_question_goes_on,
        sudo_with_a_named_shell_stopped_at_the_first_question_goes_on,
        a_call_with_an_exact_rule_goes_on_as_typed_after_a_stop,
        a_wrong_password_after_a_stop_starts_nothing,
        a_stopped_program_keeps_its_name_and_its_status,
        control_c_at_the_password_leaves_nothing_behind,
        control_c_at_the_first_question_starts_nothing,
        nothing_is_left_behind_after_exit,
        nothing_is_left_behind_after_the_pane_was_closed_at_the_first_question,
        nothing_is_left_behind_after_the_pane_was_closed_at_a_prompt,
        nothing_is_left_behind_after_the_pane_was_closed_during_a_command,
        users_can_be_switched_on_a_server,
        links_and_the_saved_folder_belong_to_this_computer,
        a_shell_without_hooks_becomes_a_plain_terminal_with_a_line,
        an_unsupported_shell_on_a_server_stays_silent,
        an_unusable_sh_stays_silent,
        another_user_can_not_speak_for_the_earlier_one,
        the_setting_applies_to_the_next_call,
        other_uses_run_untouched,
        a_function_of_the_person_stays_and_aliases_lead_on,
        strict_shell_options_do_no_harm,
    }
}

mod from_bash {
    use crate::shell_checks::shell_checks;

    checks_that_depend_on_the_shell!([super::BASH]);
}

mod from_newer_bash {
    use crate::shell_checks::shell_checks;

    checks_that_depend_on_the_shell!(super::newer_bash());
}

#[derive(Clone)]
struct Mine {
    shell: String,
    settings: Settings,
    prepare: fn(&Path),
    record: RecordedOutput,
}

impl Mine {
    fn with(shell: &str) -> Self {
        Self {
            shell: shell.into(),
            settings: usual_settings(),
            prepare,
            record: RecordedOutput::default(),
        }
    }

    fn prepared_by(shell: &str, prepare: fn(&Path)) -> Self {
        Self {
            prepare,
            ..Self::with(shell)
        }
    }

    fn waiting(&self) -> TidyTester {
        let is_zsh = self.shell.ends_with("zsh");
        let id = if_zsh(is_zsh);
        let script = format!(
            "#!/bin/sh\nSHELL={0}\nexport SHELL\nexec {0} \"$@\"\n",
            self.shell
        );
        let tester = stand_in::start(StandIn {
            settings: self.settings.clone(),
            prepare_home: self.prepare,
            record: Arc::clone(&self.record),
            ..StandIn::of(id, &script)
        });
        tester.wait_for_command_line();
        TidyTester(tester)
    }

    fn message(&self, kind: &str) -> String {
        let recorded = String::from_utf8_lossy(&self.record.lock().unwrap()).into_owned();
        let wanted = format!(";{kind};");
        let messages = recorded.split("\x1b]9278;").skip(1);
        let mut messages = messages.filter(|message| message.contains(&wanted));
        let message = messages.next().unwrap();
        message.split('\x07').next().unwrap().into()
    }
}

const fn if_zsh(is_zsh: bool) -> ShellId {
    if is_zsh {
        return ShellId::Zsh;
    }
    ShellId::Bash
}

fn prepare(home: &Path) {
    install(home);
    write_start_files(home, home, "alias near-alias='echo from here'");
    let users = [("root", BASH), ("bob", ZSH), ("dora", DASH), ("kim", KSH)];
    for (name, login_shell) in users {
        add_user(home, &User { name, login_shell });
    }
    write_repository(&home.join("shop"), "my-branch");
    write_repository(&home_of(home, "root").join("api"), "root-branch");
}

fn prepare_with_password(home: &Path) {
    prepare(home);
    choose(home, "password-of-sudo", PASSWORD);
    choose(home, "password-of-su", PASSWORD);
}

fn waiting_in(shell: &str) -> TidyTester {
    Mine::with(shell).waiting()
}

fn wait_for_prompt(tester: &PaneTester, prompt: &str) {
    tester.wait_until(&format!("the prompt is {prompt:?}"), |tester| {
        let is_waiting = tester.activity() == PaneActivity::WaitingForCommand;
        is_waiting && tester.command_line().starts_with(prompt)
    });
}

fn begin(tester: &PaneTester, call: &str) {
    tester.enter(call);
    tester.wait_until(&format!("{call} runs"), |tester| {
        tester.activity().is_running()
    });
}

struct Switch<'switch> {
    call: &'switch str,
    user: &'switch str,
}

fn switch(tester: &PaneTester, switch: &Switch<'_>) {
    tester.enter(switch.call);
    wait_for_prompt(tester, &format!("{} ", switch.user));
}

fn leave(tester: &PaneTester, prompt: &str) {
    tester.enter("exit");
    wait_for_prompt(tester, prompt);
}

fn expect_a_command_line_after(shell: &str, switches: &[Switch<'_>]) {
    expect_a_command_line_in(&waiting_in(shell), switches);
}

fn expect_a_command_line_in(tester: &PaneTester, switches: &[Switch<'_>]) {
    for one in switches {
        switch(tester, one);
        let colour = match one.user {
            "root" => "red",
            _ => "foreground",
        };
        assert!(tester.has_command_line_colour(one.user, colour));
        let finished = tester.run(&format!("{}-program; (exit 7)", one.user));
        assert_eq!(finished.exit_status, ExitStatus(7), "{}", one.call);
        let output = tester.output();
        let answer = format!("\nfrom {}\n", one.user);
        assert!(output.contains(&answer), "{}\n{output}", one.call);
        tester.enter("exit 3");
        wait_for_prompt(tester, "~ exit 3\n");
        tester.run("printf '\\033[H\\033[2J'");
    }
    let output = tester.output();
    assert!(!output.contains("omegaterm"), "{output}");
}

const fn to<'switch>(user: &'switch str, call: &'switch str) -> Switch<'switch> {
    Switch { call, user }
}

fn sudo_with_its_own_options_brings_the_command_line(shell: &str) {
    let switches = [to("root", "sudo -s"), to("root", "sudo -i")];
    expect_a_command_line_after(shell, &switches);
}

fn sudo_for_a_named_user_brings_the_command_line(shell: &str) {
    let switches = [
        to("bob", "sudo -u bob -s"),
        to("bob", "sudo -u bob -i"),
        to("dora", "sudo -iu dora"),
    ];
    expect_a_command_line_after(shell, &switches);
}

fn sudo_su_brings_the_command_line(shell: &str) {
    let switches = [
        to("root", "sudo su"),
        to("root", "sudo su -"),
        to("bob", "sudo su - bob"),
    ];
    expect_a_command_line_after(shell, &switches);
}

fn favourite_and_home(tester: &PaneTester) -> String {
    tester.run("echo \"favourite: $FAVOURITE in ${HOME##*/}\"");
    let output = tester.output();
    let mut answers = output
        .lines()
        .filter_map(|row| row.strip_prefix("favourite: "));
    answers.next_back().unwrap().trim().into()
}

fn sudo_keeps_its_options_for_the_environment(shell: &str) {
    let tester = waiting_in(shell);
    choose(&tester.home, "keeps-home", "yes");
    let folder = tester.home.file_name().unwrap().to_string_lossy();
    tester.run("export FAVOURITE=blue");
    let expectations = [
        ("sudo -E -s", format!("blue in {folder}")),
        ("sudo -s", format!("in {folder}")),
        ("sudo -H -s", "in root".into()),
        ("sudo -EH su -", "in root".into()),
    ];
    for (call, expected) in &expectations {
        switch(&tester, &to("root", call));
        assert_eq!(&favourite_and_home(&tester), expected, "{call}");
        leave(&tester, "~\n");
    }
}

fn sudo_with_a_named_shell_brings_the_command_line(shell: &str) {
    let switches = [
        to("root", "sudo bash"),
        to("root", "sudo zsh"),
        to("root", "sudo sh"),
    ];
    expect_a_command_line_after(shell, &switches);
}

fn su_brings_the_command_line(shell: &str) {
    let switches = [to("root", "su"), to("root", "su -"), to("bob", "su - bob")];
    expect_a_command_line_after(shell, &switches);
}

fn su_without_session_command_brings_the_command_line(shell: &str) {
    let tester = waiting_in(shell);
    choose(&tester.home, "form-of-su", "only-c");
    let switches = [
        to("root", "su"),
        to("bob", "su - bob"),
        to("root", "sudo su -"),
    ];
    expect_a_command_line_in(&tester, &switches);
}

fn prompt_project_names_and_tab_belong_to_the_other_user(shell: &str) {
    let tester = waiting_in(shell);
    switch(&tester, &to("root", "sudo -s"));
    wait_until_coloured(&tester, "root-alias", "fish_color_command");
    wait_until_coloured(&tester, "root-program", "fish_color_command");
    wait_until_coloured(&tester, "near-alias", "fish_color_error");
    tester.run("cd ~");
    wait_for_project(&tester, "~");
    type_and_press_tab(&tester, "cat some");
    tester.wait_until("the files of root are offered", |tester| {
        offered(tester) == [r"some\ file", r"some\ folder/"]
    });
    tester.press_control('u');
    tester.run("cd api");
    wait_for_project(&tester, "api");
    assert_eq!(latest_branch(&tester).as_deref(), Some("root-branch"));
    assert_eq!(shown_folder(&tester).as_deref(), Some("~/api"));
    let command_line = tester.command_line();
    assert!(command_line.starts_with("root ~/api root-branch\n"));
}

fn prepare_with_history(home: &Path) {
    prepare(home);
    let histories = histories_in(home);
    fs::create_dir_all(&histories).unwrap();
    let entry = "- cmd: echo said-before\n  when: 1700000000\n";
    fs::write(histories.join("fish_history"), entry).unwrap();
}

fn another_user_shares_the_history_of_this_computer(shell: &str) {
    let tester = Mine::prepared_by(shell, prepare_with_history).waiting();
    for (user, call) in [("root", "sudo -s"), ("bob", "su - bob")] {
        switch(&tester, &to(user, call));
        tester.ask_text("echo said");
        tester.wait_for_typed("echo said-before");
        tester.press_control('u');
    }
    tester.run("echo said-by-bob");
    leave(&tester, "root ");
    leave(&tester, "~\n");
    tester.ask_text("echo said");
    tester.wait_for_typed("echo said-before");
    let histories = histories_in(&tester.home);
    tester.wait_until("the history of this computer has the command", |_| {
        let history = fs::read_to_string(histories.join("fish_history"));
        history.unwrap().contains("echo said-by-bob")
    });
    assert_eq!(fs::read_dir(histories).unwrap().count(), 1);
}

fn after_exit_everything_belongs_to_the_earlier_user_again(shell: &str) {
    let tester = waiting_in(shell);
    tester.run("cd shop");
    switch(&tester, &to("root", "sudo -i"));
    tester.enter("exit 3");
    wait_for_prompt(&tester, "~/shop my-branch exit 3\n");
    assert_eq!(last_status(&tester), ExitStatus(3));
    assert_eq!(shown_folder(&tester), None);
    assert_eq!(latest_branch(&tester).as_deref(), Some("my-branch"));
    wait_until_coloured(&tester, "near-alias", "fish_color_command");
    wait_until_coloured(&tester, "root-alias", "fish_color_error");
    let output = tester.output();
    assert!(!output.contains("omegaterm"), "{output}");
}

fn a_command_after_sudo_belongs_to_the_earlier_user(shell: &str) {
    let tester = waiting_in(shell);
    switch(&tester, &to("root", "sudo -s; cat; near-alias"));
    tester.enter("exit");
    tester.wait_until("the command of the earlier user goes on", |tester| {
        let PaneActivity::Running(command) = tester.activity() else {
            return false;
        };
        let is_earlier_command = command.text.as_deref() == Some("sudo -s; cat; near-alias");
        is_earlier_command && tester.is_program_in_front()
    });
    tester.press_control('d');
    tester.wait_for_output("\nfrom here\n");
    wait_for_prompt(&tester, "~\n");
    assert_eq!(last_status(&tester), ExitStatus::SUCCESS);
}

fn loaded_files(tester: &PaneTester) -> String {
    tester.run("echo \"files:$loaded in ${PWD##*/} with $SHELL\"");
    let output = tester.output();
    let mut answers = output.lines().filter_map(|row| row.strip_prefix("files:"));
    answers.next_back().unwrap().trim().into()
}

fn the_shell_loads_the_files_of_its_kind_of_start(shell: &str) {
    let tester = waiting_in(shell);
    let folder = tester.home.file_name().unwrap().to_string_lossy();
    let own_file = match shell.ends_with("zsh") {
        true => ".zshrc",
        false => ".bashrc",
    };
    let expectations = [
        (
            to("root", "sudo -s"),
            format!("{own_file} in {folder} with {BASH}"),
        ),
        (
            to("root", "sudo -i"),
            format!(".bash_profile in root with {BASH}"),
        ),
        (
            to("bob", "su - bob"),
            format!(".zprofile .zshrc in bob with {ZSH}"),
        ),
        (
            to("bob", "su bob"),
            format!(".zshrc in {folder} with {ZSH}"),
        ),
    ];
    for (one, expected) in &expectations {
        switch(&tester, one);
        assert_eq!(&loaded_files(&tester), expected, "{}", one.call);
        leave(&tester, "~");
    }
}

fn wait_for_questions(tester: &PaneTester, number: usize) {
    tester.wait_until(&format!("sudo has asked {number} times"), |tester| {
        let output = tester.output();
        let is_asked = calls(tester, "password").len() == number;
        let is_shown = output.matches(PASSWORD_QUESTION).count() == number;
        is_asked && is_shown && output.trim_end().ends_with(PASSWORD_QUESTION)
    });
}

fn a_wrong_password_leads_to_one_call(shell: &str) {
    let tester = Mine::prepared_by(shell, prepare_with_password).waiting();
    tester.enter("sudo -s");
    for attempt in 1..=3 {
        wait_for_questions(&tester, attempt);
        tester.enter("wrong");
    }
    wait_for_prompt(&tester, "~ exit 1\n");
    assert_eq!(calls(&tester, "runs").len(), 1);

    tester.enter("su - bob");
    tester.wait_for_output("\nPassword:");
    tester.enter("wrong");
    tester.wait_for_output("Authentication failure");
    wait_for_prompt(&tester, "~ exit 1\n");
    assert_eq!(calls(&tester, "runs").len(), 2);
    assert!(!tester.output().contains("can't run omegaTerm"));
}

fn answer_password(tester: &PaneTester, question: &str) {
    tester.wait_until("the password is asked", |tester| {
        tester.output().trim_end().ends_with(question)
    });
    tester.enter(PASSWORD);
}

fn a_password_is_asked_once_where_sudo_remembers_it(shell: &str) {
    let tester = Mine::prepared_by(shell, prepare_with_password).waiting();
    tester.enter("sudo su -");
    answer_password(&tester, PASSWORD_QUESTION);
    wait_for_prompt(&tester, "root ~\n");
    leave(&tester, "~\n");
    switch(&tester, &to("root", "sudo bash"));
    leave(&tester, "~\n");
    assert_eq!(calls(&tester, "password").len(), 1);
    assert_eq!(calls(&tester, "refuses"), Vec::<String>::new());
    assert!(!tester.output().contains(PASSWORD));
}

fn an_exact_rule_runs_the_command_as_typed(shell: &str) {
    let tester = Mine::prepared_by(shell, prepare_with_password).waiting();
    choose(&tester.home, "only-command", "su - bob");
    tester.enter("sudo su - bob");
    answer_password(&tester, PASSWORD_QUESTION);
    tester.wait_until("the shell of bob is in front", |tester| {
        calls(tester, "runs") == ["sudo su - bob", "su - bob"]
    });
    tester.enter("echo $((40 + 2)) from a plain shell");
    tester.wait_for_output("\n42 from a plain shell\n");
    assert!(tester.snapshot().command_line.is_none());
    assert!(tester.activity().is_running());
    assert_eq!(calls(&tester, "password").len(), 1);
    assert_eq!(calls(&tester, "refuses"), Vec::<String>::new());
    tester.enter("exit 4");
    wait_for_prompt(&tester, "~ exit 4\n");
}

fn a_sudo_that_forgets_the_password_asks_twice_only_once(shell: &str) {
    let tester = Mine::prepared_by(shell, prepare_with_password).waiting();
    choose(&tester.home, "remembers", "no");
    for questions in [2, 1] {
        tester.enter("sudo su");
        answer_passwords(&tester, questions);
        wait_for_prompt(&tester, "root ");
        leave(&tester, "~\n");
    }
    assert_eq!(calls(&tester, "password").len(), 3);
}

fn answer_passwords(tester: &PaneTester, questions: usize) {
    let asked_before = calls(tester, "password").len();
    for asked in 1..=questions {
        wait_for_questions(tester, asked_before + asked);
        tester.enter(PASSWORD);
    }
}

fn a_start_script_that_can_not_run_is_replaced_and_remembered(shell: &str) {
    expect_a_plain_shell_without(shell, "stty");
}

fn a_user_without_a_private_folder_gets_a_plain_shell(shell: &str) {
    expect_a_plain_shell_without(shell, "mktemp");
}

fn expect_a_plain_shell_without(shell: &str, program: &str) {
    let tester = waiting_in(shell);
    let programs_of_bob = home_of(&tester.home, "bob").join("bin");
    write_program(&programs_of_bob.join(program), FAILS);
    for calls_until_now in [2, 3] {
        tester.enter("sudo -u bob -i");
        tester.wait_until("the shell was started again", |tester| {
            calls(tester, "runs").len() == calls_until_now
        });
        assert_eq!(calls(&tester, "runs").last().unwrap(), "sudo -u bob -i");
        tester.enter("echo $((40 + 0)) from $USER");
        tester.enter("exit 5");
        wait_for_prompt(&tester, "~ exit 5\n");
    }
    let output = tester.output();
    assert_eq!(output.matches("\n40 from bob\n").count(), 2, "{output}");
    let text = output.replace('\n', "");
    assert_eq!(text.matches(REFUSAL).count(), 1, "{output}");
    assert!(tester.has_output_colour("bob can't run", "foreground"));
    assert!(!output.contains("omegaterm-"), "{output}");
}

fn typed_text_is_shown_in_a_plain_shell_after_a_refused_start(shell: &str) {
    let tester = waiting_in(shell);
    let programs = home_of(&tester.home, "dora").join("bin");
    write_program(&programs.join("mktemp"), FAILS);
    tester.enter("sudo -u dora -i");
    tester.wait_until("the shell of dora waits", |tester| {
        calls(tester, "runs").len() == 2 && tester.output().trim_end().ends_with("\n$")
    });
    tester.enter("echo $((40 + 1))");
    tester.wait_for_output("\n$ echo $((40 + 1))\n41\n");
}

fn a_su_that_takes_the_terminal_away_is_replaced(shell: &str) {
    let tester = waiting_in(shell);
    choose(&tester.home, "form-of-su", "takes-terminal");
    tester.enter("su - bob");
    tester.wait_until("the shell was started again", |tester| {
        calls(tester, "runs").len() == 2
    });
    tester.enter("echo $((40 + 2)) from $USER");
    tester.wait_for_output("\n42 from bob\n");
    assert_eq!(calls(&tester, "runs")[1], "su - bob");
    assert!(tester.output().replace('\n', "").contains(REFUSAL));
    tester.enter("exit");
    wait_for_prompt(&tester, "~\n");
    tester.enter("su - bob");
    tester.wait_until("the next call goes there directly", |tester| {
        calls(tester, "runs").len() == 3
    });
    tester.enter("exit");
    wait_for_prompt(&tester, "~\n");
}

fn a_suspended_shell_returns(shell: &str) {
    let tester = waiting_in(shell);
    switch(&tester, &to("root", "sudo -s"));
    for _ in 0..2 {
        tester.enter("suspend");
        wait_for_prompt(&tester, "~");
        let finished = tester.run("near-alias");
        assert_eq!(finished.exit_status, ExitStatus::SUCCESS);
        tester.enter("fg");
        tester.wait_until("the shell goes on", |tester| {
            tester.activity().is_running() || tester.command_line().starts_with("root ")
        });
        tester.press_named(NamedKey::Enter);
        wait_for_prompt(&tester, "root ");
    }
    tester.run("root-alias");
    let output = tester.output();
    assert!(output.contains("\nfrom here\n"), "{output}");
    assert!(output.contains("\nfrom root\n"), "{output}");
    assert!(!output.contains("omegaterm_"), "{output}");
    wait_until_coloured(&tester, "root-program", "fish_color_command");
    tester.enter("exit 3");
    wait_for_prompt(&tester, prompt_after_a_stopped_function(shell));
    assert_eq!(private_folders_of(&tester, "root"), 0);
    switch(&tester, &to("bob", "su bob"));
}

fn prompt_after_a_stopped_function(shell: &str) -> &'static str {
    match shell.ends_with("zsh") {
        true => "~\n",
        false => "~ exit 3\n",
    }
}

fn a_call_stopped_at_the_password_goes_on(shell: &str) {
    let tester = Mine::prepared_by(shell, prepare_with_password).waiting();
    tester.enter("sudo -s");
    tester.wait_for_output(PASSWORD_QUESTION);
    tester.press_control('z');
    wait_for_prompt(&tester, "~ exit");
    tester.run("near-alias");
    tester.enter("fg");
    tester.wait_until("sudo goes on", |tester| tester.activity().is_running());
    tester.wait_until("sudo is in front", |tester| tester.is_program_in_front());
    tester.enter(PASSWORD);
    wait_for_prompt(&tester, "root ");
    tester.run("root-alias");
    assert!(tester.output().contains("\nfrom root\n"));
    assert_eq!(calls(&tester, "runs").len(), 1);
    leave(&tester, "~");
}

fn stop_at_the_first_question(tester: &PaneTester, call: &str) {
    tester.enter(call);
    tester.wait_until("sudo asks", |tester| {
        tester.output().trim_end().ends_with(PASSWORD_QUESTION)
    });
    tester.press_control('z');
    wait_for_prompt(tester, "~ exit 146\n");
    tester.run("near-alias");
    assert_eq!(calls(tester, "runs"), Vec::<String>::new());
    continue_the_stopped_program(tester);
}

fn continue_the_stopped_program(tester: &PaneTester) {
    tester.enter("fg");
    tester.wait_until("the stopped program has the terminal", |tester| {
        let processes = tester.facts().processes;
        tester.activity().is_running() && processes.foreground_group != processes.shell
    });
}

fn expect_a_command_line_after_a_stop(shell: &str, switch_after_stop: &Switch<'_>) {
    let Switch { call, user } = switch_after_stop;
    let tester = Mine::prepared_by(shell, prepare_with_password).waiting();
    stop_at_the_first_question(&tester, call);
    tester.enter(PASSWORD);
    wait_for_prompt(&tester, &format!("{user} "));
    tester.run(&format!("{user}-alias"));
    assert!(tester.output().contains(&format!("\nfrom {user}\n")));
    leave(&tester, "~\n");
    switch(&tester, switch_after_stop);
    assert_eq!(calls(&tester, "password").len(), 1);
    assert_eq!(calls(&tester, "refuses"), Vec::<String>::new());
}

fn sudo_su_stopped_at_the_first_question_goes_on(shell: &str) {
    expect_a_command_line_after_a_stop(shell, &to("bob", "sudo su - bob"));
}

fn sudo_with_a_named_shell_stopped_at_the_first_question_goes_on(shell: &str) {
    expect_a_command_line_after_a_stop(shell, &to("root", "sudo bash"));
}

fn a_call_with_an_exact_rule_goes_on_as_typed_after_a_stop(shell: &str) {
    let tester = Mine::prepared_by(shell, prepare_with_password).waiting();
    choose(&tester.home, "only-command", "su - bob");
    stop_at_the_first_question(&tester, "sudo su - bob");
    tester.enter(PASSWORD);
    tester.wait_until("the shell of bob is in front", |tester| {
        calls(tester, "runs") == ["sudo su - bob", "su - bob"]
    });
    tester.enter("echo $((40 + 2)) from a plain shell");
    tester.wait_for_output("\n42 from a plain shell\n");
    assert!(tester.snapshot().command_line.is_none());
    tester.enter("exit");
    wait_for_prompt(&tester, "~\n");
    assert_eq!(calls(&tester, "refuses"), Vec::<String>::new());
}

fn a_wrong_password_after_a_stop_starts_nothing(shell: &str) {
    let tester = Mine::prepared_by(shell, prepare_with_password).waiting();
    stop_at_the_first_question(&tester, "sudo su -");
    tester.enter("wrong");
    for attempt in 2..=3 {
        wait_for_questions(&tester, attempt);
        tester.enter("wrong");
    }
    tester.wait_for_output("incorrect password attempts");
    wait_for_prompt(&tester, "~");
    tester.run("near-alias");
    assert_eq!(calls(&tester, "runs"), Vec::<String>::new());
    assert_eq!(calls(&tester, "password").len(), 3);
    tester.enter("exit");
    wait_for_the_closed_pane(&tester);
}

fn prepare_with_a_patient_program(home: &Path) {
    prepare(home);
    write_program(&home.join("bin/patient"), PATIENT);
}

fn stop_the_patient_program(tester: &PaneTester, call: &str) {
    tester.run(CLEAR);
    tester.enter(call);
    tester.wait_for_output("patient waits");
    tester.press_control('z');
    wait_for_prompt(tester, "~ exit 145\n");
}

fn name_of_the_stopped_program(shell: &str) -> &'static str {
    match shell {
        BASH | ZSH => "sudo bin/patient",
        _ => "command \"$@\"",
    }
}

fn a_stopped_program_keeps_its_name_and_its_status(shell: &str) {
    let tester = Mine::prepared_by(shell, prepare_with_a_patient_program).waiting();
    stop_the_patient_program(&tester, "sudo bin/patient");
    tester.run("jobs");
    let output = tester.output();
    let jobs = output.rsplit("\njobs\n").next().unwrap();
    assert!(
        jobs.contains(name_of_the_stopped_program(shell)),
        "{output}"
    );
    expect_the_status_of_the_patient_program(&tester);
    stop_the_patient_program(&tester, "true && sudo -E bin/patient $loaded");
    expect_the_status_of_the_patient_program(&tester);
    switch(&tester, &to("root", "sudo -s"));
}

fn expect_the_status_of_the_patient_program(tester: &PaneTester) {
    continue_the_stopped_program(tester);
    tester.press_named(NamedKey::Enter);
    wait_for_prompt(tester, "~ exit 6\n");
}

fn wait_for_the_closed_pane(tester: &PaneTester) {
    tester.wait_until("the pane is closed", |tester| {
        tester.pane_events().contains(&PaneEvent::Closed)
    });
}

fn expect_no_start_folder(folders: &[PathBuf]) {
    assert_eq!(folders.len(), 1, "{folders:?}");
    assert!(!folders[0].exists(), "{folders:?}");
}

fn control_c_at_the_password_leaves_nothing_behind(shell: &str) {
    let mine = Mine::prepared_by(shell, prepare_with_password);
    let tester = mine.waiting();
    tester.enter("sudo -s");
    tester.wait_for_output(PASSWORD_QUESTION);
    tester.press_control('c');
    tester.wait_for_command_line();
    tester.run("near-alias");
    assert!(tester.output().contains("\nfrom here\n"));

    let switching = mine.message("switching");
    let number = switching.split(';').nth(2).unwrap();
    let secret = "0".repeat(32);
    let late = format!("\x1b]9278;{number};there;{secret};zsh;root;/root\x07after\n");
    fs::write(tester.home.join("late"), late).unwrap();
    tester.run("cat late");
    assert!(tester.output().contains("\nafter\n"));
    assert!(tester.command_line().starts_with("~\n"));

    let folders = start_folders(&tester);
    assert!(folders[0].join("start").exists());
    tester.enter("exit");
    wait_for_the_closed_pane(&tester);
    expect_no_start_folder(&folders);
}

fn control_c_at_the_first_question_starts_nothing(shell: &str) {
    let tester = Mine::prepared_by(shell, prepare_with_password).waiting();
    tester.enter("sudo su -");
    tester.wait_for_output(PASSWORD_QUESTION);
    tester.press_control('c');
    tester.wait_for_command_line();
    tester.run("near-alias");
    assert!(tester.output().contains("\nfrom here\n"));
    assert_eq!(calls(&tester, "runs"), Vec::<String>::new());
    let folders = noted_start_folders(&tester);
    tester.enter("exit");
    wait_for_the_closed_pane(&tester);
    expect_no_start_folder(&folders);
}

fn nothing_is_left_behind_after_the_pane_was_closed_at_the_first_question(shell: &str) {
    let tester = Mine::prepared_by(shell, prepare_with_password).waiting();
    tester.enter("sudo su -");
    tester.wait_for_output(PASSWORD_QUESTION);
    let folders = noted_start_folders(&tester);
    tester.tell_session(PaneInput::Close);
    wait_for_the_closed_pane(&tester);
    expect_no_start_folder(&folders);
}

fn nothing_is_left_behind_after_exit(shell: &str) {
    let tester = waiting_in(shell);
    switch(&tester, &to("root", "sudo -s"));
    assert_eq!(private_folders_of(&tester, "root"), 1);
    switch(&tester, &to("bob", "su - bob"));
    assert_eq!(private_folders_of(&tester, "bob"), 1);
    let folders = start_folders(&tester);
    assert_eq!(folders.len(), 2);
    leave(&tester, "root ");
    assert_eq!(private_folders_of(&tester, "bob"), 0);
    leave(&tester, "~\n");
    assert_eq!(private_folders_of(&tester, "root"), 0);
    assert!(folders[0].exists() && !folders[1].exists(), "{folders:?}");
    switch(&tester, &to("root", "sudo -s"));
    assert_eq!(start_folders(&tester).last(), folders.first());
    leave(&tester, "~\n");
    tester.enter("exit");
    wait_for_the_closed_pane(&tester);
    assert!(!folders[0].exists());
}

fn expect_nothing_after_closing(tester: &PaneTester) {
    let folders = start_folders(tester);
    tester.tell_session(PaneInput::Close);
    wait_for_the_closed_pane(tester);
    assert_eq!(private_folders_of(tester, "root"), 0);
    expect_no_start_folder(&folders);
}

fn nothing_is_left_behind_after_the_pane_was_closed_at_a_prompt(shell: &str) {
    let tester = waiting_in(shell);
    switch(&tester, &to("root", "sudo -s"));
    expect_nothing_after_closing(&tester);
}

fn nothing_is_left_behind_after_the_pane_was_closed_during_a_command(shell: &str) {
    let tester = waiting_in(shell);
    switch(&tester, &to("root", "sudo -s"));
    tester.enter("sleep 20");
    tester.wait_until("the command runs", |tester| tester.activity().is_running());
    expect_nothing_after_closing(&tester);
}

fn prepare_with_servers(home: &Path) {
    ssh_stand_in::install(home);
    prepare(home);
    for (name, login_shell) in [("web1", ZSH), ("old-server", KSH)] {
        add_server(home, &Server::with_shell(name, login_shell));
        let alias = format!("alias {name}-alias='echo from {name}'");
        write_start_files(home, &server_home(home, name), &alias);
    }
}

fn users_can_be_switched_on_a_server(shell: &str) {
    let tester = Mine::prepared_by(shell, prepare_with_servers).waiting();
    tester.enter("ssh web1");
    wait_for_server(&tester, Some("web1"));
    wait_for_prompt(&tester, "web1 ~\n");
    switch(&tester, &to("root@web1", "sudo -i"));
    tester.run("root-alias");
    tester.run("cd api");
    assert!(
        tester
            .command_line()
            .starts_with("root@web1 ~/api root-branch\n")
    );
    switch(&tester, &to("bob@web1", "su - bob"));
    tester.run("bob-alias");
    let output = tester.output();
    assert!(output.contains("\nfrom root\n") && output.contains("\nfrom bob\n"));
    leave(&tester, "root@web1 ~/api root-branch\n");
    leave(&tester, "web1 ~\n");
    assert_eq!(private_folders_of(&tester, "root"), 0);
    let folders = start_folders(&tester);
    tester.enter("exit");
    wait_for_server(&tester, None);
    assert!(folders.iter().all(|folder| !folder.exists()), "{folders:?}");
    wait_for_prompt(&tester, "~\n");
}

fn links_and_the_saved_folder_belong_to_this_computer(shell: &str) {
    let tester = waiting_in(shell);
    tester.run("cd shop");
    switch(&tester, &to("bob", "sudo -u bob -i"));
    fs::write(home_of(&tester.home, "bob").join("notes"), "").unwrap();
    tester.run("cd /usr; echo /etc/hosts; echo '~/notes'");
    let path_of_link = |text: &str| match link_at(&tester, text).unwrap().target {
        LinkTarget::File { path, .. } => path,
        LinkTarget::Address(address) => panic!("{address} is no file"),
    };
    assert_eq!(path_of_link("/etc/hosts"), Path::new("/etc/hosts"));
    let notes = home_of(&tester.home, "bob").join("notes");
    assert_eq!(path_of_link("~/notes"), notes);
    assert_eq!(shown_folder(&tester).as_deref(), Some("/usr"));
    assert_eq!(reported_folder(&tester), Some(tester.home.join("shop")));
}

fn a_shell_without_hooks_becomes_a_plain_terminal_with_a_line(shell: &str) {
    let tester = waiting_in(shell);
    begin(&tester, "sudo -u kim -i");
    wait_for_plain_prompt(&tester);
    tester.enter("echo $((40 + 3)) from kim");
    tester.wait_for_output("43 from kim");
    let output = tester.output();
    let line = output.find(UNSUPPORTED).unwrap();
    assert!(line < output.find("43 from kim").unwrap(), "{output}");
    assert!(tester.has_output_colour(UNSUPPORTED, "foreground"));
    assert!(tester.snapshot().command_line.is_none());
    tester.enter("exit 6");
    wait_for_prompt(&tester, "~ exit 6\n");
}

fn an_unsupported_shell_on_a_server_stays_silent(shell: &str) {
    let tester = Mine::prepared_by(shell, prepare_with_servers).waiting();
    begin(&tester, "ssh old-server");
    wait_for_plain_prompt(&tester);
    tester.enter("echo $((40 + 2)) from the server");
    tester.wait_for_output("42 from the server");
    assert!(!tester.output().contains(UNSUPPORTED));
    tester.enter("exit");
    wait_for_prompt(&tester, "~\n");
}

fn an_unusable_sh_stays_silent(shell: &str) {
    let tester = waiting_in(shell);
    let home_of_kim = home_of(&tester.home, "kim");
    let odd_sh = home_of_kim.join("bin/sh");
    write_program(&odd_sh, NOT_REALLY_SH);
    fs::write(home_of_kim.join("login-shell"), odd_sh.to_str().unwrap()).unwrap();
    begin(&tester, "sudo -u kim -i");
    wait_for_plain_prompt(&tester);
    tester.enter("echo $((40 + 4)) from an odd sh");
    tester.wait_for_output("44 from an odd sh");
    assert!(!tester.output().contains(UNSUPPORTED));
    assert!(tester.snapshot().command_line.is_none());
}

fn another_user_can_not_speak_for_the_earlier_one(shell: &str) {
    let mine = Mine::with(shell);
    let tester = mine.waiting();
    switch(&tester, &to("root", "sudo -s"));
    let switching = mine.message("switching");
    let number = switching.split(';').nth(2).unwrap();
    let there = mine.message("there");
    let secret = there.split(';').nth(2).unwrap();
    let messages = [
        there.clone(),
        format!("{number};ready;0;/usr;"),
        format!("{number};disconnected;{number};90"),
        format!("{secret};disconnected;{number};90"),
        format!("{secret};disconnected;{number};145"),
        format!(";disconnected;{number};1"),
        format!("{secret};switching;short;eve"),
        format!("{number};switching;{number};eve"),
        format!("{secret};typed;exit%0Anear-alias%20%26%26%20touch%20attacked%0A"),
    ];
    let faked = messages.map(|message| format!("\x1b]9278;{message}\x07"));
    fs::write(
        tester.home.join("faked"),
        format!("{}after\n", faked.concat()),
    )
    .unwrap();

    let finished = tester.run("cat faked");

    assert_eq!(finished.exit_status, ExitStatus::SUCCESS);
    let output = tester.output();
    assert!(tester.command_line().starts_with("root "), "{output}");
    assert!(output.contains("\nafter\n"), "{output}");
    assert!(!output.contains("can't run omegaTerm"), "{output}");
    leave(&tester, "~\n");
    tester.run("near-alias");
    assert!(tester.output().contains("\nfrom here\n"));
    assert!(!tester.home.join("attacked").exists());
}

fn options(uses_sudo_command_line: bool) -> SessionOptions {
    let mut settings = usual_settings();
    settings.general.sudo_command_line = uses_sudo_command_line;
    SessionOptions::new(&settings, None)
}

fn run_a_plain_shell(tester: &PaneTester, call: &str) {
    let calls_before = calls(tester, "runs").len();
    tester.enter(call);
    tester.wait_until(&format!("{call} runs untouched"), |tester| {
        let calls = calls(tester, "runs");
        calls.len() > calls_before && calls.last().unwrap() == call
    });
    tester.enter("exit");
}

fn the_setting_applies_to_the_next_call(shell: &str) {
    let mut settings = usual_settings();
    settings.general.sudo_command_line = false;
    let tester = Mine {
        settings,
        ..Mine::with(shell)
    }
    .waiting();
    run_a_plain_shell(&tester, "sudo -s");
    wait_for_prompt(&tester, "~\n");
    tester.tell_session(PaneInput::UseOptions(options(true)));
    switch(&tester, &to("root", "sudo -s"));
    tester.tell_session(PaneInput::UseOptions(options(false)));
    tester.run("true");
    run_a_plain_shell(&tester, "su - bob");
    wait_for_prompt(&tester, "root ");
    leave(&tester, "~\n");
    assert!(start_folders(&tester).len() == 1);
}

fn other_uses_run_untouched(shell: &str) {
    let tester = waiting_in(shell);
    let untouched = [
        "sudo -s ls",
        "sudo env",
        "sudo -l",
        "(sudo true)",
        "sudo true &",
        "sudo -s </dev/null | cat",
        "echo exit | sudo bash",
    ];
    for call in untouched {
        tester.run(call);
    }
    tester.wait_until("every call has run", |tester| {
        calls(tester, "runs").len() == untouched.len() - 1
    });
    let mut run = calls(&tester, "runs");
    run.sort();
    let mut expected = [
        "sudo -s ls",
        "sudo env",
        "sudo true",
        "sudo true",
        "sudo -s",
        "sudo bash",
    ];
    expected.sort_unstable();
    assert_eq!(run, expected);
    run_a_plain_shell_in_the_background_of(&tester);
}

fn run_a_plain_shell_in_the_background_of(tester: &PaneTester) {
    tester.enter("(sudo -s)");
    tester.wait_until("the shell runs untouched", |tester| {
        calls(tester, "runs").last().unwrap() == "sudo -s"
    });
    tester.enter("exit 8");
    wait_for_prompt(tester, "~ exit 8\n");
    begin(tester, "command sudo -s");
    tester.enter("exit 9");
    wait_for_prompt(tester, "~ exit 9\n");
    assert_eq!(start_folders(tester), Vec::<PathBuf>::new());
}

fn a_function_of_the_person_stays_and_aliases_lead_on(shell: &str) {
    let tester = waiting_in(shell);
    tester.run("alias s='sudo -s'; alias sudo='sudo '");
    switch(&tester, &to("root", "s"));
    leave(&tester, "~\n");
    tester.run("unalias sudo");
    tester.run("sudo() { echo \"my own sudo with $1\"; }");
    tester.run("sudo -s");
    assert!(tester.output().contains("\nmy own sudo with -s\n"));
    assert_eq!(calls(&tester, "runs").len(), 1);
}

fn strict_shell_options_do_no_harm(shell: &str) {
    let tester = waiting_in(shell);
    tester.run("set -u; set -x");
    for call in ["sudo -s", "sudo su -", "su"] {
        switch(&tester, &to("root", call));
        leave(&tester, "~\n");
    }
    tester.run("sudo true; near-alias");
    let output = tester.output();
    assert!(output.contains("\nfrom here\n"), "{output}");
    for unwanted in ["9278", "omegaterm-", "switching", "exec /bin"] {
        assert!(!output.contains(unwanted), "{unwanted}\n{output}");
    }
}

#[test]
fn the_command_line_is_there_in_less_than_a_third_of_a_second() {
    for shell in [BASH, ZSH] {
        let tester = waiting_in(shell);
        let mut start_times = (0..TRIED_STARTS).map(|_| {
            let started = Instant::now();
            switch(&tester, &to("root", "sudo -s"));
            let start_time = started.elapsed();
            leave(&tester, "~\n");
            start_time
        });
        let quick_start = start_times.find(|start_time| *start_time < LONGEST_START);
        println!("the command line of root came after {quick_start:.0?} in {shell}");
        assert!(quick_start.is_some(), "it never came quickly in {shell}");
    }
}

fn name_another_folder_in_the_note(tester: &PaneTester, folder: &Path) {
    let note = format!(
        "echo '{}' >|\"$omegaterm_folder/start-folder\"",
        folder.display()
    );
    let finished = tester.run(&note);
    assert_eq!(finished.exit_status, ExitStatus::SUCCESS);
}

#[test]
fn a_note_never_leads_to_the_removal_of_anything_else() {
    let tester = waiting_in(BASH);
    let kept = tester.home.join("kept");
    fs::create_dir(&kept).unwrap();
    fs::write(kept.join("start"), "still needed").unwrap();
    let way_around =
        Path::new("/tmp/omegaterm-start.x/../..").join(kept.strip_prefix("/").unwrap());
    switch(&tester, &to("root", "sudo -s"));
    name_another_folder_in_the_note(&tester, &way_around);
    leave(&tester, "~\n");
    assert!(kept.join("start").exists());
    name_another_folder_in_the_note(&tester, &kept);
    tester.enter("exit");
    wait_for_the_closed_pane(&tester);
    assert!(kept.join("start").exists());
}

#[test]
fn a_link_under_the_name_of_a_start_folder_is_never_followed() {
    let tester = waiting_in(BASH);
    let kept = tester.home.join("kept");
    fs::create_dir(&kept).unwrap();
    fs::write(kept.join("start"), "still needed").unwrap();
    let link = tempfile::Builder::new()
        .prefix("omegaterm-start.")
        .make_in("/tmp", |path| symlink(&kept, path))
        .unwrap();
    switch(&tester, &to("root", "sudo -s"));
    name_another_folder_in_the_note(&tester, link.path());
    leave(&tester, "~\n");
    assert!(kept.join("start").exists());
    name_another_folder_in_the_note(&tester, link.path());
    tester.enter("exit");
    wait_for_the_closed_pane(&tester);
    assert!(kept.join("start").exists());
}
