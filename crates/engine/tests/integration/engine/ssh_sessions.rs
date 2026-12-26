use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use omegaterm_engine::command_line::session::{PaneInput, SessionOptions};
use omegaterm_engine::contract::activity::{ExitStatus, PaneActivity};
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::input::NamedKey;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::ShellId;

use super::pane_tester::{PaneTester, Plan, usual_settings};
use super::project_names::{latest_branch, wait_for_project, write_repository};
use super::remote_shells::{
    DASH, READY_WITHOUT_LINE_FEED, SH, histories_in, newer_bash, offered, real_command_line,
    reported_folder, shown_folder, type_and_press_tab,
};
use super::ssh_stand_in::{
    ROUTER, Server, add_router, add_server, connections, cut_connection, install, latest_server,
    name_the_account, private_folders_on, server_home, suspend_ssh, wait_for_server,
};
use super::stand_in::{self, RecordedOutput, StandIn};
use crate::scripts_to_run::write_program;

const BASH: &str = "/bin/bash";
const ZSH: &str = "/bin/zsh";
const LONG_PATIENCE: Duration = Duration::from_secs(60);
const LONGEST_STOP: Duration = Duration::from_millis(600);
const SUSPENDED: &str = "[suspend ssh]";
const SERVER_WITHOUT_HOOKS_THAT_TYPES: &str = r#"#!/bin/sh
number=${2#*9278\\;}
number=${number%%\\;*}
secret=0123456789abcdef0123456789abcdef
stty -echo
printf '\033]9278;%s;there;%s;other;me;/home/me\007' "$number" "$secret"
until [ "$line" = omegaterm-end ]; do read -r line; done
: >"$HOME/has-read-the-hooks"
until [ -e "$HOME/may-go-on" ]; do sleep 0.01; done
printf '\033]9278;%s;early;%%0A~%%1A%%0A\007the server waits\n' "$secret"
while read -r line; do echo "the server got <$line>"; done
"#;

macro_rules! checks_that_depend_on_the_shell {
    ($shells:expr) => {
        shell_checks! {
            $shells =>
            a_login_with_a_password_brings_the_command_line,
            after_exit_everything_belongs_to_this_computer_again,
            a_lost_connection_is_shown,
            a_server_can_not_speak_for_this_computer,
            a_suspended_connection_leaves_a_command_line_and_returns,
            strict_shell_options_do_no_harm,
        }
    };
}

mod from_zsh {
    use crate::shell_checks::shell_checks;

    shell_checks! {
        [super::ZSH] =>
        a_login_with_a_password_brings_the_command_line,
        prompt_project_names_and_tab_belong_to_the_server,
        each_server_has_a_history_of_its_own,
        after_exit_everything_belongs_to_this_computer_again,
        a_command_after_ssh_runs_on_this_computer,
        a_lost_connection_is_shown,
        a_connection_lost_in_a_full_screen_program_leaves_a_usable_terminal,
        text_for_a_lost_server_never_runs_on_this_computer,
        text_typed_right_after_the_login_arrives_once,
        a_router_becomes_a_plain_terminal_and_is_remembered,
        another_login_shell_makes_a_plain_terminal,
        sh_as_the_login_shell_brings_the_command_line,
        ssh_typed_in_dash_runs_untouched,
        a_second_server_can_be_reached_from_the_first,
        a_connection_from_server_to_server_can_be_lost,
        a_server_can_not_speak_for_this_computer,
        a_server_without_hooks_can_not_type_into_ssh,
        no_script_is_sent_when_the_setting_is_off,
        a_suspended_connection_leaves_a_command_line_and_returns,
        control_c_at_the_password_leaves_nothing_behind,
        text_typed_while_ssh_ends_goes_to_the_shell_here,
        aliases_and_variables_lead_to_the_server,
        a_function_of_the_person_stays,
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
struct Local {
    shell: String,
    settings: Settings,
    patience: Option<Duration>,
    record: RecordedOutput,
}

impl Local {
    fn with(shell: &str) -> Self {
        Self {
            shell: shell.into(),
            settings: usual_settings(),
            patience: None,
            record: RecordedOutput::default(),
        }
    }

    fn waiting(&self) -> PaneTester {
        let id = if_zsh(&self.shell).unwrap_or(ShellId::Bash);
        let script = format!("#!/bin/sh\nexec {} \"$@\"\n", self.shell);
        let tester = stand_in::start(StandIn {
            settings: self.settings.clone(),
            patience: self.patience,
            prepare_home: prepare,
            record: Arc::clone(&self.record),
            ..StandIn::of(id, &script)
        });
        tester.wait_for_command_line();
        tester
    }

    fn recorded(&self) -> String {
        String::from_utf8_lossy(&self.record.lock().unwrap()).into_owned()
    }

    fn message(&self, kind: &str) -> String {
        let wanted = format!(";{kind};");
        let recorded = self.recorded();
        let messages = recorded.split("\x1b]9278;").skip(1);
        let mut messages = messages.filter(|message| message.contains(&wanted));
        let message = messages.next().unwrap();
        message.split('\x07').next().unwrap().into()
    }
}

fn if_zsh(shell: &str) -> Option<ShellId> {
    shell.ends_with("zsh").then_some(ShellId::Zsh)
}

fn prepare(home: &Path) {
    install(home);
    let web1 = Server::with_shell("web1", ZSH);
    let secure = Server {
        password: "open sesame",
        ..Server::with_shell("secure", BASH)
    };
    let ksh = Server::with_shell("old-server", "/bin/ksh");
    let mac = Server::with_shell("mac", SH);
    let debian = Server::with_shell("debian", DASH);
    let web2 = Server::with_shell("web2", BASH);
    for server in [web1, web2, secure, ksh, mac, debian] {
        add_server(home, &server);
    }
    add_router(home);
    name_the_account(home, "web2", "deploy");
    write_repository(&home.join("shop"), "local-branch");
    write_repository(&server_home(home, "web1").join("api"), "far-branch");
}

fn waiting_in(shell: &str) -> PaneTester {
    Local::with(shell).waiting()
}

fn begin_ssh_to(tester: &PaneTester, server: &str) {
    tester.enter(&format!("ssh {server}"));
    tester.wait_until("ssh runs", |tester| tester.activity().is_running());
}

fn connected_to(tester: &PaneTester, server: &str) {
    tester.enter(&format!("ssh {server}"));
    wait_for_server(tester, Some(server));
}

fn leave_server(tester: &PaneTester, back_on: Option<&str>) {
    tester.enter("exit");
    wait_for_server(tester, back_on);
}

pub fn wait_for_plain_prompt(tester: &PaneTester) {
    tester.wait_until("a shell without hooks waits", |tester| {
        tester.output().trim_end().ends_with("\n$")
    });
}

pub fn last_status(tester: &PaneTester) -> ExitStatus {
    tester.finished_commands().pop().unwrap().exit_status
}

fn a_login_with_a_password_brings_the_command_line(shell: &str) {
    let tester = waiting_in(shell);
    tester.enter("ssh secure");
    tester.wait_for_output("password:");
    assert!(tester.activity().is_running());
    assert_eq!(latest_server(&tester), None);
    tester.enter("wrong");
    tester.wait_for_output("try again.");
    tester.enter("open sesame");
    wait_for_server(&tester, Some("secure"));
    assert_eq!(tester.activity(), PaneActivity::WaitingForCommand);
    assert!(tester.command_line().starts_with("secure ~\n"));
    assert!(tester.has_command_line_colour("secure", "fish_color_host"));
    let finished = tester.run("secure-alias; (exit 7)");
    assert_eq!(finished.exit_status, ExitStatus(7));
    assert!(tester.command_line().starts_with("secure ~ exit 7\n"));
    let output = tester.output();
    assert!(output.contains("\nfrom secure\n"), "{output}");
    assert!(
        !output.contains("open sesame") && !output.contains("9278"),
        "{output}"
    );
}

pub fn wait_until_coloured(tester: &PaneTester, name: &str, role: &str) {
    tester.press_control('u');
    tester.ask_text(name);
    tester.wait_until(&format!("{name} has the colour {role}"), |tester| {
        tester.has_command_line_colour(name, role)
    });
    tester.press_control('u');
}

fn prompt_project_names_and_tab_belong_to_the_server(shell: &str) {
    let tester = waiting_in(shell);
    connected_to(&tester, "web1");
    wait_for_project(&tester, "~");
    assert_eq!(latest_branch(&tester), None);
    wait_until_coloured(&tester, "web1-alias", "fish_color_command");
    wait_until_coloured(&tester, "web1-program", "fish_color_command");
    wait_until_coloured(&tester, "near-alias", "fish_color_error");
    type_and_press_tab(&tester, "cat some");
    tester.wait_until("the files of the server are offered", |tester| {
        offered(tester) == [r"some\ file", r"some\ folder/"]
    });
    tester.press_control('u');
    tester.run("cd api");
    wait_for_project(&tester, "api");
    assert_eq!(latest_branch(&tester).as_deref(), Some("far-branch"));
    assert_eq!(shown_folder(&tester).as_deref(), Some("~/api"));
    assert!(tester.command_line().starts_with("web1 ~/api far-branch\n"));
    assert_eq!(reported_folder(&tester), None);
}

fn each_server_has_a_history_of_its_own(shell: &str) {
    let tester = waiting_in(shell);
    tester.run("echo said-here");
    connected_to(&tester, "web1");
    tester.run("echo said-on-web1");
    leave_server(&tester, None);
    connected_to(&tester, "web1");
    leave_server(&tester, None);
    let histories = histories_in(&tester.home);
    let history_of = |name: &str| fs::read_to_string(histories.join(name)).unwrap_or_default();
    let here = history_of("fish_history");
    let far = history_of("ssh_web1_2eexample_history");
    assert!(here.contains("said-here") && !here.contains("said-on-web1"));
    assert!(far.contains("said-on-web1") && !far.contains("said-here"));
}

fn after_exit_everything_belongs_to_this_computer_again(shell: &str) {
    let tester = waiting_in(shell);
    tester.run("cd shop");
    connected_to(&tester, "web1");
    assert_eq!(private_folders_on(&tester, "web1"), 1);
    tester.enter("exit 3");
    wait_for_server(&tester, None);
    assert_eq!(last_status(&tester), ExitStatus(3));
    assert_eq!(shown_folder(&tester), None);
    assert_eq!(latest_branch(&tester).as_deref(), Some("local-branch"));
    assert!(
        tester
            .command_line()
            .starts_with("~/shop local-branch exit 3\n")
    );
    assert_eq!(reported_folder(&tester), Some(tester.home.join("shop")));
    wait_until_coloured(&tester, "near-alias", "fish_color_command");
    wait_until_coloured(&tester, "web1-alias", "fish_color_error");
    tester.run("near-alias");
    let output = tester.output();
    assert!(
        output.contains("\nConnection to web1 closed.\n"),
        "{output}"
    );
    assert!(output.contains("\nfrom here\n"), "{output}");
    assert!(
        !output.contains("omegaterm") && !output.contains("Back on"),
        "{output}"
    );
    assert_eq!(private_folders_on(&tester, "web1"), 0);
}

fn a_command_after_ssh_runs_on_this_computer(shell: &str) {
    let tester = waiting_in(shell);
    tester.enter("ssh web1; cat; near-alias");
    wait_for_server(&tester, Some("web1"));
    tester.enter("exit");
    tester.wait_until("the command here goes on", |tester| {
        latest_server(tester).is_none() && tester.is_program_in_front()
    });
    let PaneActivity::Running(command) = tester.activity() else {
        panic!("nothing is running");
    };
    assert_eq!(command.text.as_deref(), Some("ssh web1; cat; near-alias"));
    tester.press_control('d');
    tester.wait_for_output("\nfrom here\n");
    tester.wait_for_command_line();
    assert_eq!(last_status(&tester), ExitStatus::SUCCESS);
}

fn a_lost_connection_is_shown(shell: &str) {
    let tester = waiting_in(shell);
    connected_to(&tester, "web1");
    tester.run("web1-alias");
    tester.ask_text("typed for web1");
    tester.wait_for_typed("typed for web1");
    cut_connection(&tester, "web1");
    wait_for_server(&tester, None);
    let output = tester.output();
    assert!(
        output.contains("Broken pipe\nBack on this computer.\n"),
        "{output}"
    );
    assert!(tester.has_output_colour("Back on this computer.", "foreground"));
    assert!(
        tester.command_line().ends_with("exit 255\n❯\n"),
        "{:?}",
        tester.command_line()
    );
    tester.run("near-alias");
    assert!(tester.output().contains("\nfrom here\n"));
    tester.wait_until("the folder on the server is gone", |tester| {
        private_folders_on(tester, "web1") == 0
    });
}

fn a_connection_lost_in_a_full_screen_program_leaves_a_usable_terminal(shell: &str) {
    let tester = waiting_in(shell);
    connected_to(&tester, "web1");
    let mouse_before = tester.snapshot().modes.mouse;
    tester.enter("printf '\\033[?1049h\\033[?1000h\\033[31mfull screen'; cat");
    tester.wait_for_output("full screen");
    assert!(tester.snapshot().modes.has_alternate_screen);
    assert_ne!(tester.snapshot().modes.mouse, mouse_before);
    cut_connection(&tester, "web1");
    wait_for_server(&tester, None);
    tester.run("near-alias");
    let output = tester.output();
    assert!(output.contains("\nBack on this computer.\n"), "{output}");
    assert!(output.contains("\nfrom here\n"), "{output}");
    assert!(!output.contains("\nfull screen"), "{output}");
    assert!(tester.has_output_colour("Back on this computer.", "foreground"));
    assert!(!tester.snapshot().modes.has_alternate_screen);
    assert_eq!(tester.snapshot().modes.mouse, mouse_before);
}

fn text_for_a_lost_server_never_runs_on_this_computer(shell: &str) {
    let tester = Local {
        patience: Some(LONG_PATIENCE),
        ..Local::with(shell)
    }
    .waiting();
    connected_to(&tester, "web1");
    tester.run("for keymap in emacs viins vicmd; do bindkey -M $keymap -r '^N'; done");
    tester.enter("near-alias");
    tester.enter("near-alias");
    tester.wait_until_quiet();
    cut_connection(&tester, "web1");
    wait_for_server(&tester, None);
    tester.run("echo ready again");
    let output = tester.output();
    assert!(output.contains("\nready again\n"), "{output}");
    assert!(!output.contains("from here"), "{output}");
}

fn text_typed_right_after_the_login_arrives_once(shell: &str) {
    let tester = waiting_in(shell);
    begin_ssh_to(&tester, "web1");
    tester.enter("echo typed early");
    tester.wait_for_output("\ntyped early\n");
    wait_for_server(&tester, Some("web1"));
    let output = tester.output();
    assert_eq!(output.matches("\ntyped early\n").count(), 1, "{output}");
    assert!(output.contains("web1 ~\n❯ echo typed early\n"), "{output}");
}

fn a_router_becomes_a_plain_terminal_and_is_remembered(shell: &str) {
    let tester = waiting_in(shell);
    let explanation = "router can't run omegaTerm's command line. Connecting again without it. \
                       You may\nhave to log in again.\n";
    tester.enter("ssh router");
    tester.wait_for_output("router>");
    tester.enter("show version");
    tester.wait_for_output("the router did show version");
    assert_eq!(
        connections(&tester),
        ["router with the script", "router plainly"]
    );
    assert_eq!(latest_server(&tester), None);
    assert!(tester.activity().is_running());
    tester.enter("exit");
    tester.wait_for_command_line();
    assert_eq!(last_status(&tester), ExitStatus::SUCCESS);

    tester.enter(&format!("ssh {ROUTER}"));
    tester.wait_until("the router has answered twice", |tester| {
        connections(tester).len() == 3 && tester.output().ends_with("router>\n")
    });
    assert_eq!(connections(&tester)[2], "router plainly");
    let output = tester.output();
    assert_eq!(output.matches(explanation).count(), 1, "{output}");
    assert!(!output.contains("omegaterm-"), "{output}");
    tester.enter("exit");
    tester.wait_for_command_line();
}

#[test]
fn a_server_without_room_for_a_private_folder_is_reached_plainly() {
    let tester = waiting_in(ZSH);
    let programs = server_home(&tester.home, "web1").join("bin");
    write_program(&programs.join("mktemp"), "#!/bin/sh\nexit 1\n");
    tester.enter("ssh web1");
    tester.wait_until("the server is reached without the script", |tester| {
        connections(tester) == ["web1 with the script", "web1 plainly"]
    });
    tester.wait_for_output("web1 can't run omegaTerm's command line.");
    tester.enter("exit 5");
    tester.wait_for_command_line();
    assert_eq!(last_status(&tester), ExitStatus(5));
}

fn prepare_with_quotes_of_csh(home: &Path) {
    prepare(home);
    let start_file = home.join(".zshrc");
    let usual = fs::read_to_string(&start_file).unwrap();
    fs::write(start_file, format!("setopt csh_junkie_quotes\n{usual}")).unwrap();
}

#[test]
fn zsh_with_quotes_of_csh_connects_again_after_a_refused_script() {
    let tester = stand_in::start(StandIn {
        prepare_home: prepare_with_quotes_of_csh,
        ..StandIn::of(ShellId::Zsh, "#!/bin/sh\nexec /bin/zsh \"$@\"\n")
    });
    tester.wait_for_command_line();
    tester.enter("ssh router");
    tester.wait_for_output("router>");
    assert_eq!(
        connections(&tester),
        ["router with the script", "router plainly"]
    );
    tester.enter("exit");
    tester.wait_for_command_line();
    assert_eq!(last_status(&tester), ExitStatus::SUCCESS);
}

fn another_login_shell_makes_a_plain_terminal(shell: &str) {
    let tester = waiting_in(shell);
    begin_ssh_to(&tester, "old-server");
    wait_for_plain_prompt(&tester);
    tester.enter("echo $((40 + 2)) from ksh");
    tester.wait_for_output("42 from ksh");
    assert_eq!(latest_server(&tester), None);
    assert_eq!(real_command_line(&tester), None);
    assert!(tester.activity().is_running());
    assert!(tester.snapshot().command_line.is_none());
    tester.enter("exit 4");
    tester.wait_for_command_line();
    assert_eq!(last_status(&tester), ExitStatus(4));
    assert_eq!(connections(&tester), ["old-server with the script"]);
    tester.run("near-alias");
    assert!(tester.output().contains("\nfrom here\n"));
}

fn expect_a_command_line_on(tester: &PaneTester, server: &str) {
    connected_to(tester, server);
    assert!(tester.command_line().starts_with(&format!("{server} ~\n")));
    let finished = tester.run(&format!("{server}-alias; (exit 7)"));
    assert_eq!(finished.exit_status, ExitStatus(7));
    assert!(tester.output().contains(&format!("\nfrom {server}\n")));
    type_and_press_tab(tester, "cat some");
    tester.wait_until("the files of the server are offered", |tester| {
        offered(tester) == [r"some\ file", r"some\ folder/"]
    });
    tester.press_control('u');
    tester.enter("exit 3");
    wait_for_server(tester, None);
    assert_eq!(last_status(tester), ExitStatus(3));
    assert_eq!(private_folders_on(tester, server), 0);
}

fn sh_as_the_login_shell_brings_the_command_line(shell: &str) {
    let tester = waiting_in(shell);
    for server in ["mac", "debian"] {
        expect_a_command_line_on(&tester, server);
    }
    tester.run("near-alias");
    let output = tester.output();
    assert!(output.contains("\nfrom here\n"), "{output}");
    assert!(!output.contains("omegaterm"), "{output}");
}

fn ssh_typed_in_dash_runs_untouched(shell: &str) {
    let tester = waiting_in(shell);
    connected_to(&tester, "debian");
    tester.enter("ssh web2");
    tester.wait_until("the second server is reached plainly", |tester| {
        connections(tester).last().unwrap() == "web2 plainly"
    });
    tester.enter("exit 5");
    tester.wait_for_output("Connection to web2 closed.");
    tester.wait_for_command_line();
    assert_eq!(latest_server(&tester).as_deref(), Some("debian"));
    assert_eq!(last_status(&tester), ExitStatus(5));
}

#[test]
fn an_empty_enter_in_a_newer_bash_brings_the_prompt_back_without_a_line_feed() {
    let Some(bash) = newer_bash() else {
        return;
    };
    let tester = waiting_in(ZSH);
    let server = server_home(&tester.home, "web2");
    fs::write(server.join("login-shell"), bash).unwrap();
    connected_to(&tester, "web2");
    tester.run(READY_WITHOUT_LINE_FEED);
    let commands_before_enter = tester.finished_commands().len();
    tester.press_enter_and_wait_for_the_next_prompt();
    assert_eq!(tester.finished_commands().len(), commands_before_enter);
    tester.run("web2-alias");
    assert!(tester.output().contains("\nfrom web2\n"));
}

fn a_second_server_can_be_reached_from_the_first(shell: &str) {
    let tester = waiting_in(shell);
    connected_to(&tester, "web1");
    connected_to(&tester, "web2");
    assert!(tester.command_line().starts_with("deploy@web2 ~\n"));
    tester.run("web2-alias");
    assert!(tester.output().contains("\nfrom web2\n"));
    leave_server(&tester, Some("web1"));
    assert!(tester.command_line().starts_with("web1 ~\n"));
    tester.run("web1-alias");
    assert!(tester.output().contains("\nfrom web1\n"));
    type_and_press_tab(&tester, "cat 'some f");
    tester.wait_until("files of the first server are offered", |tester| {
        offered(tester).len() == 2
    });
    tester.press_control('u');
    leave_server(&tester, None);
    tester.run("near-alias");
    assert!(tester.output().contains("\nfrom here\n"));
}

fn a_connection_from_server_to_server_can_be_lost(shell: &str) {
    let tester = waiting_in(shell);
    connected_to(&tester, "web1");
    connected_to(&tester, "web2");
    cut_connection(&tester, "web2");
    wait_for_server(&tester, Some("web1"));
    assert!(tester.output().contains("\nBack on web1.\n"));
    connected_to(&tester, "web2");
    cut_connection(&tester, "web1");
    wait_for_server(&tester, None);
    assert!(tester.output().contains("\nBack on this computer.\n"));
}

fn a_server_can_not_speak_for_this_computer(shell: &str) {
    let local = Local::with(shell);
    let tester = local.waiting();
    connected_to(&tester, "web1");
    let connecting = local.message("connecting");
    let number = connecting.split(';').nth(2).unwrap();
    let there = local.message("there");
    let secret = there.split(';').nth(2).unwrap();
    let messages = [
        there.clone(),
        format!("{number};ready;0;/usr;"),
        format!("{number};disconnected;{number};255"),
        format!("{secret};disconnected;{number};255"),
        format!("{secret};disconnected;{number};1"),
        format!(";disconnected;{number};255"),
        format!("{secret};connecting;short;web9;web9;22;me"),
        format!("{secret};typed;%0A~%1A"),
    ];
    let faked = messages.map(|message| format!("\x1b]9278;{message}\x07"));
    let file = server_home(&tester.home, "web1").join("faked");
    fs::write(file, format!("{}after\n", faked.concat())).unwrap();

    let finished = tester.run("cat faked");

    let output = tester.output();
    assert!(!output.contains(SUSPENDED), "{output}");
    assert_eq!(finished.exit_status, ExitStatus::SUCCESS);
    assert_eq!(latest_server(&tester).as_deref(), Some("web1"));
    let command_line = tester.command_line();
    assert!(
        command_line.starts_with("web1 ~\n"),
        "{command_line}\n{}",
        tester.output()
    );
    assert!(tester.output().contains("\nafter\n"));
    assert!(!tester.output().contains("Back on"));
    leave_server(&tester, None);
    tester.run("near-alias");
    let output = tester.output();
    assert!(output.contains("\nfrom here\n"), "{output}");
    assert!(!output.contains(SUSPENDED), "{output}");
}

fn a_server_without_hooks_can_not_type_into_ssh(shell: &str) {
    let tester = waiting_in(shell);
    let server = server_home(&tester.home, "old-server");
    let login_shell = server.join("own-shell");
    write_program(&login_shell, SERVER_WITHOUT_HOOKS_THAT_TYPES);
    fs::write(server.join("login-shell"), login_shell.to_str().unwrap()).unwrap();
    begin_ssh_to(&tester, "old-server");
    tester.wait_until("the server has read the hooks", |_| {
        server.join("has-read-the-hooks").exists()
    });
    tester.enter("typed by the person");
    fs::write(server.join("may-go-on"), "").unwrap();

    tester.wait_until("the server or ssh has read a line", |tester| {
        let output = tester.output();
        output.contains("the server got") || output.contains(SUSPENDED)
    });
    let output = tester.output();
    assert!(!output.contains(SUSPENDED), "{output}");
    let received = "the server waits\nthe server got <typed by the person>\n";
    assert!(output.contains(received), "{output}");
    assert!(tester.activity().is_running());
}

fn options(uses_ssh_command_line: bool) -> SessionOptions {
    let mut settings = usual_settings();
    settings.general.ssh_command_line = uses_ssh_command_line;
    SessionOptions::new(&settings, None)
}

fn no_script_is_sent_when_the_setting_is_off(shell: &str) {
    let mut settings = usual_settings();
    settings.general.ssh_command_line = false;
    let tester = Local {
        settings,
        ..Local::with(shell)
    }
    .waiting();
    tester.enter("ssh web1; near-alias");
    tester.wait_until("the server's own prompt is there", |tester| {
        connections(tester) == ["web1 plainly"] && tester.is_program_in_front()
    });
    tester.enter("exit");
    tester.wait_for_output("\nfrom here\n");
    assert_eq!(latest_server(&tester), None);

    tester.wait_for_command_line();
    tester.tell_session(PaneInput::UseOptions(options(true)));
    connected_to(&tester, "web1");
    tester.tell_session(PaneInput::UseOptions(options(false)));
    tester.run("true");
    tester.enter("ssh web2; web1-alias");
    tester.wait_until("the second server is reached plainly", |tester| {
        connections(tester).last().unwrap() == "web2 plainly"
    });
    tester.enter("exit");
    tester.wait_for_output("\nfrom web1\n");
    assert_eq!(latest_server(&tester).as_deref(), Some("web1"));
}

fn a_suspended_connection_leaves_a_command_line_and_returns(shell: &str) {
    let tester = waiting_in(shell);
    connected_to(&tester, "web1");
    tester.enter("read first; read second");
    tester.wait_until("the command runs", |tester| tester.activity().is_running());
    suspend_ssh(&tester);
    wait_for_server(&tester, None);
    tester.run("near-alias");
    assert!(tester.output().contains("\nfrom here\n"));
    assert!(!tester.output().contains("Back on"));

    tester.enter("fg");
    tester.wait_until("ssh goes on", |tester| tester.activity().is_running());
    assert_eq!(latest_server(&tester), None);
    tester.press_named(NamedKey::Enter);
    wait_for_server(&tester, Some("web1"));
    tester.run("web1-alias");
    assert!(tester.output().contains("\nfrom web1\n"));
    wait_until_coloured(&tester, "web1-program", "fish_color_command");
    leave_server(&tester, None);
    tester.run("echo here again");
    assert!(tester.output().contains("\nhere again\n"));
    connected_to(&tester, "web2");
}

const SLOW_STTY: &str = r#"#!/bin/sh
if [ "$*" = -echo ] && [ -e "$HOME/is-slow" ]; then
    : >"$HOME/is-waiting"
    sleep 0.2
fi
exec /bin/stty "$@"
"#;

fn text_typed_while_ssh_ends_goes_to_the_shell_here(shell: &str) {
    let tester = waiting_in(shell);
    write_program(&tester.home.join("programs/stty"), SLOW_STTY);
    connected_to(&tester, "web1");
    fs::write(tester.home.join("is-slow"), "").unwrap();
    tester.enter("exit 3");
    tester.wait_until("the end of ssh is being reported", |tester| {
        tester.home.join("is-waiting").exists()
    });
    tester.enter("near-alias");
    tester.wait_for_output("\nfrom here\n");
    wait_for_server(&tester, None);
    let output = tester.output();
    assert_eq!(output.matches("\nfrom here\n").count(), 1, "{output}");
    assert!(!output.contains("omegaterm-"), "{output}");
}

fn control_c_at_the_password_leaves_nothing_behind(shell: &str) {
    let local = Local::with(shell);
    let tester = local.waiting();
    tester.enter("ssh secure");
    tester.wait_for_output("password:");
    tester.press_control('c');
    tester.wait_for_command_line();
    tester.run("near-alias");
    assert!(tester.output().contains("\nfrom here\n"));

    let connecting = local.message("connecting");
    let number = connecting.split(';').nth(2).unwrap();
    let secret = "0".repeat(32);
    let late = format!("\x1b]9278;{number};there;{secret};zsh;me;/home/me\x07after\n");
    fs::write(tester.home.join("late"), late).unwrap();
    tester.run("cat late");
    assert!(tester.output().contains("\nafter\n"));
    assert_eq!(latest_server(&tester), None);
    connected_to(&tester, "web1");
}

fn aliases_and_variables_lead_to_the_server(shell: &str) {
    let tester = waiting_in(shell);
    tester.run("server=web1; alias s='ssh -p 2222'; alias ssh='ssh -p 22'");
    tester.enter("s $server");
    wait_for_server(&tester, Some("web1"));
    leave_server(&tester, None);
    connected_to(&tester, "web1");
    leave_server(&tester, None);
    let expected = ["web1 with the script", "web1 with the script"];
    assert_eq!(connections(&tester), expected);
}

fn a_function_of_the_person_stays(shell: &str) {
    let tester = waiting_in(shell);
    tester.run("ssh() { echo \"my own ssh to $1\"; }");
    tester.run("ssh web1");
    assert!(tester.output().contains("\nmy own ssh to web1\n"));
    tester.run("unset -f ssh");
    tester.enter("command ssh web1; near-alias");
    tester.wait_until("the server is reached plainly", |tester| {
        connections(tester) == ["web1 plainly"] && tester.is_program_in_front()
    });
    tester.enter("exit");
    tester.wait_for_output("\nfrom here\n");
}

fn strict_shell_options_do_no_harm(shell: &str) {
    let tester = waiting_in(shell);
    tester.run("set -u; set -x");
    connected_to(&tester, "web1");
    leave_server(&tester, None);
    tester.run("ssh web1 far | cat; near-alias");
    let output = tester.output();
    assert!(output.contains("\nfrom here\n"), "{output}");
    for unwanted in ["9278", "omegaterm-", "connecting", "exec sh"] {
        assert!(!output.contains(unwanted), "{unwanted}\n{output}");
    }
    let expected = ["web1 with the script", "web1 with the script"];
    assert_eq!(connections(&tester), expected);
}

#[test]
fn the_saved_folder_stays_the_one_of_this_computer() {
    let tester = waiting_in(ZSH);
    tester.run("mkdir shop; cd shop");
    let shop = tester.home.join("shop");
    connected_to(&tester, "web1");
    tester.run("cd api");
    let folders = tester.pane_events().into_iter();
    let folders: Vec<_> = folders
        .filter_map(|event| match event {
            PaneEvent::FolderChanged(folder) => Some(folder),
            _ => None,
        })
        .collect();
    assert_eq!(folders, [shop]);
}

const LINUX: &str = r#"#!/bin/sh
for start_script; do :; done
export HOME="${0%/*}" SHELL=/bin/bash TMPDIR="${0%/*}"
cd "$HOME"
exec sh -c "$start_script"
"#;

#[test]
fn a_server_can_be_reached_from_a_distribution() {
    let tester = stand_in::start(StandIn {
        prepare_home: prepare,
        start_folder: Some(r"C:\Users\me".into()),
        ..StandIn::of(ShellId::Wsl("Ubuntu".into()), LINUX)
    });
    tester.wait_for_command_line();
    connected_to(&tester, "web1");
    tester.run("cd api");
    assert_eq!(reported_folder(&tester), Some(tester.home.clone()));
    cut_connection(&tester, "web1");
    wait_for_server(&tester, None);
    assert!(tester.output().contains("\nBack on Ubuntu (WSL).\n"));
    assert_eq!(shown_folder(&tester).as_deref(), Some("~"));
    tester.run("near-alias");
    assert!(tester.output().contains("\nfrom here\n"));
}

#[test]
fn stopping_everything_on_a_server_is_quick() {
    let tester = PaneTester::start(Plan {
        prepare_home: prepare,
        ..Plan::for_shell(ShellId::Zsh)
    });
    tester.wait_for_command_line();
    connected_to(&tester, "web1");

    let asked = Instant::now();
    tester.engine.request(Request::StopAllPanes);
    tester.wait_until("everything has stopped", |tester| {
        tester.events().last() == Some(&Event::AllPanesStopped)
    });

    let time_to_stop = asked.elapsed();
    assert!(time_to_stop < LONGEST_STOP, "{time_to_stop:?}");
}
