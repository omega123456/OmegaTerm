use std::fs;
use std::path::{Path, PathBuf};

use omegaterm_engine::contract::activity::PaneActivity;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::remote::{
    LoginNotice, RepeatableLogin, ServerName, ServerSplit, ShownFolder,
};
use omegaterm_engine::contract::requests::{Request, ServerPaneLaunch};
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::{PaneLaunch, ShellId};
use omegaterm_engine::contract::snapshot::PaneSize;
use omegaterm_engine::folders::PersonalFolders;
use omegaterm_engine::logging;

use super::login_notices::{connecting, notices, wait_for_notice};
use super::pane_tester::{PaneTester, Plan, usual_settings};
use super::privacy::text_of_files_in;
use super::remote_shells::{reported_folder, shown_folder};
use super::server_splits::latest_split;
use super::ssh_sessions::{LINUX, connected_to, prepare, wait_for_plain_prompt};
use super::ssh_stand_in::{connections, latest_server, server_home, wait_for_server};
use super::stand_in::{self, StandIn};

const UNUSUAL_FOLDER: &str = "späte 'Ordner' \"$(touch attacked)\" \\041";
const PRIVATE_FOLDER: &str = "folder-90210";

fn prepare_folders(home: &Path) {
    prepare(home);
    for server in ["web1", "web2", "secure", "old-server"] {
        for folder in [UNUSUAL_FOLDER, PRIVATE_FOLDER] {
            fs::create_dir(server_home(home, server).join(folder)).unwrap();
        }
    }
}

fn login_to(server: &str, folder: PathBuf) -> RepeatableLogin {
    RepeatableLogin {
        server: ServerName::new(server),
        command: format!("ssh {server}"),
        folder: Some(folder),
    }
}

fn to_unusual_folder(home: &Path) -> RepeatableLogin {
    login_to("web1", server_home(home, "web1").join(UNUSUAL_FOLDER))
}

fn to_missing_folder(home: &Path) -> RepeatableLogin {
    login_to("web1", server_home(home, "web1").join("gone"))
}

fn plan(login: fn(&Path) -> RepeatableLogin) -> Plan {
    Plan {
        prepare_home: prepare_folders,
        repeated_login: Some(login),
        ..Plan::for_shell(ShellId::Zsh)
    }
}

fn expect_the_folder_on(tester: &PaneTester, server: &str) {
    wait_for_server(tester, Some(server));
    let expected = format!("~/{UNUSUAL_FOLDER}").replace('\\', "/");
    assert_eq!(shown_folder(tester), Some(expected));
    assert_eq!(notices(tester), [Some(connecting(server)), None]);
    assert_eq!(connections(tester), [format!("{server} with the script")]);
    assert!(!server_home(&tester.home, server).join("attacked").exists());
}

#[test]
fn a_pane_from_zsh_opens_the_same_folder_on_the_server() {
    let tester = PaneTester::start(plan(to_unusual_folder));
    expect_the_folder_on(&tester, "web1");
    let expected = to_unusual_folder(&tester.home);
    assert_eq!(latest_split(&tester), Some(ServerSplit::Repeats(expected)));
}

#[test]
fn a_pane_from_bash_opens_the_same_folder_on_the_server() {
    let tester = PaneTester::start(Plan {
        shell: ShellId::Bash,
        ..plan(|home| login_to("web2", server_home(home, "web2").join(UNUSUAL_FOLDER)))
    });
    expect_the_folder_on(&tester, "web2");
}

#[test]
fn a_pane_from_a_distribution_opens_the_same_folder_on_the_server() {
    let tester = stand_in::start(StandIn {
        prepare_home: prepare_folders,
        repeated_login: Some(to_unusual_folder),
        ..StandIn::of(ShellId::Wsl("Ubuntu".into()), LINUX)
    });
    expect_the_folder_on(&tester, "web1");
}

fn events_of(tester: &PaneTester, wanted: PaneId) -> Vec<PaneEvent> {
    let events = tester.events().into_iter();
    let events = events.filter_map(|event| match event {
        Event::Pane { pane, event } if pane == wanted => Some(event),
        _ => None,
    });
    events.collect()
}

#[test]
fn the_reported_split_opens_a_second_pane_on_the_same_server() {
    let tester = PaneTester::start(Plan {
        prepare_home: prepare_folders,
        ..Plan::for_shell(ShellId::Zsh)
    });
    tester.wait_for_command_line();
    connected_to(&tester, "web1");
    tester.run(&format!("cd {PRIVATE_FOLDER}"));
    let Some(ServerSplit::Repeats(login)) = latest_split(&tester) else {
        panic!("the login can not be repeated");
    };
    let pane = PaneId::unique();
    tester
        .engine
        .request(Request::OpenPaneOnServer(ServerPaneLaunch {
            launch: PaneLaunch {
                pane,
                shell: ShellId::Zsh,
                folder: tester.home.clone(),
                first_command: Some("echo unwanted".into()),
                resumed_agent: None,
                is_agent_wanted_now: false,
            },
            size: PaneSize::default(),
            login: login.clone(),
        }));
    let expected = PaneEvent::ServerSplitChanged(Some(ServerSplit::Repeats(login)));
    tester.wait_until("the second pane is in the same folder", |tester| {
        events_of(tester, pane).contains(&expected)
    });
}

#[test]
fn a_missing_folder_is_noted_until_the_next_command() {
    let tester = PaneTester::start(plan(to_missing_folder));
    wait_for_server(&tester, Some("web1"));
    assert_eq!(shown_folder(&tester).as_deref(), Some("~"));
    let missing = LoginNotice::FolderNotFound {
        server: ServerName::new("web1"),
        folder: ShownFolder::new("~/gone"),
    };
    let expected = [Some(connecting("web1")), Some(missing.clone())];
    assert_eq!(notices(&tester), expected);
    tester.press_enter_and_wait_for_the_next_prompt();
    wait_for_notice(&tester, Some(&missing));
    tester.run("true");
    wait_for_notice(&tester, None);
}

#[test]
fn the_home_folder_is_never_missing() {
    let tester = PaneTester::start(plan(|home| login_to("web1", server_home(home, "web1"))));
    wait_for_server(&tester, Some("web1"));
    assert_eq!(notices(&tester), [Some(connecting("web1")), None]);
}

#[test]
fn a_pane_asks_for_the_password_again_and_then_opens_the_folder() {
    let tester = PaneTester::start(plan(|home| {
        login_to("secure", server_home(home, "secure").join(UNUSUAL_FOLDER))
    }));
    tester.wait_for_output("password:");
    assert_eq!(notices(&tester), [Some(connecting("secure"))]);
    tester.enter("wrong");
    tester.wait_for_output("try again.");
    assert!(!tester.output().contains("Ordner"), "{}", tester.output());
    tester.enter("open sesame");
    expect_the_folder_on(&tester, "secure");
}

fn commands_that_ran(tester: &PaneTester) -> Vec<String> {
    let events = tester.pane_events().into_iter();
    let commands = events.filter_map(|event| match event {
        PaneEvent::ActivityChanged(PaneActivity::Running(command)) => command.text,
        _ => None,
    });
    commands.collect()
}

#[test]
fn text_typed_from_the_start_is_never_mixed_with_the_login() {
    let tester = PaneTester::start(plan(to_unusual_folder));
    tester.enter("echo typed early");
    wait_for_server(&tester, Some("web1"));
    tester.wait_for_typed("echo typed early");
    tester.wait_until_quiet();
    assert_eq!(commands_that_ran(&tester), ["ssh web1"]);
    let output = tester.output();
    assert!(!output.contains("\ntyped early\n"), "{output}");
}

#[test]
fn the_folder_is_not_used_for_a_later_login_after_a_failed_one() {
    let tester = PaneTester::start(Plan {
        prepare_home: |home| {
            prepare_folders(home);
            fs::write(server_home(home, "web1").join("refuses"), "yes").unwrap();
        },
        ..plan(to_unusual_folder)
    });
    let failed = LoginNotice::Failed(ServerName::new("web1"));
    wait_for_notice(&tester, Some(&failed));
    tester.wait_for_command_line();
    fs::remove_file(server_home(&tester.home, "web1").join("refuses")).unwrap();
    connected_to(&tester, "web1");
    assert_eq!(shown_folder(&tester).as_deref(), Some("~"));
    wait_for_notice(&tester, None);
}

#[test]
fn the_folder_is_not_used_on_a_second_server() {
    let tester = PaneTester::start(plan(to_unusual_folder));
    wait_for_server(&tester, Some("web1"));
    connected_to(&tester, "web2");
    assert_eq!(shown_folder(&tester).as_deref(), Some("~"));
    wait_for_notice(&tester, None);
}

#[test]
fn the_folder_is_not_used_on_a_server_that_a_start_file_reaches_first() {
    let tester = PaneTester::start(Plan {
        prepare_home: |home| {
            prepare_folders(home);
            fs::write(home.join(".zlogin"), "ssh web2\n").unwrap();
        },
        ..plan(to_unusual_folder)
    });
    wait_for_server(&tester, Some("web2"));
    assert_eq!(shown_folder(&tester).as_deref(), Some("~"));
    tester.enter("exit");
    wait_for_server(&tester, Some("web1"));
    assert_ne!(shown_folder(&tester).as_deref(), Some("~"));
}

#[test]
fn a_plain_shell_on_the_server_starts_in_the_folder() {
    let tester = PaneTester::start(plan(|home| {
        let folder = server_home(home, "old-server").join(PRIVATE_FOLDER);
        login_to("old-server", folder)
    }));
    wait_for_plain_prompt(&tester);
    tester.enter("pwd | tail -c 13");
    tester.wait_for_output(&format!("\n{PRIVATE_FOLDER}\n"));
    assert_eq!(latest_server(&tester), None);
    assert_eq!(notices(&tester), [Some(connecting("old-server")), None]);
}

fn without_ssh_command_line() -> Settings {
    let mut settings = usual_settings();
    settings.general.ssh_command_line = false;
    settings
}

#[test]
fn a_pane_logs_in_plainly_while_the_setting_for_ssh_is_off() {
    let tester = PaneTester::start(Plan {
        settings: without_ssh_command_line(),
        ..plan(to_unusual_folder)
    });
    tester.wait_until("the server is reached plainly", |tester| {
        connections(tester) == ["web1 plainly"]
    });
    assert_eq!(notices(&tester), []);
    assert_eq!(latest_split(&tester), None);
}

#[test]
fn the_login_and_its_folder_are_neither_logged_nor_reported_as_a_folder_here() {
    let tester = PaneTester::start(plan(|home| {
        let login = login_to("web1", server_home(home, "web1").join(PRIVATE_FOLDER));
        RepeatableLogin {
            command: "ssh -i key-90210 web1".into(),
            ..login
        }
    }));
    let folders = PersonalFolders::in_home(&tester.home);
    folders.create().unwrap();
    let running_log = logging::start(&folders).unwrap();
    wait_for_server(&tester, Some("web1"));
    assert_eq!(shown_folder(&tester), Some(format!("~/{PRIVATE_FOLDER}")));
    tester.enter("exit");
    wait_for_server(&tester, None);
    log::logger().flush();
    drop(running_log);
    let log_text = text_of_files_in(&folders.logs());
    assert!(!log_text.contains("90210"), "{log_text}");
    assert_eq!(reported_folder(&tester), None);
}
