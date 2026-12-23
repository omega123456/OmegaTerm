use std::path::Path;

use omegaterm_engine::contract::activity::{ExitStatus, PaneActivity};
use omegaterm_engine::contract::shells::ShellId;

use super::pane_tester::{PaneTester, Plan};
use super::ssh_stand_in::{self, Server, wait_for_server};

const BASH: &str = "/bin/bash";
const ZSH: &str = "/bin/zsh";

macro_rules! from_every_shell {
    ($($check:ident),+ $(,)?) => {
        mod from_bash {
            $(
                #[test]
                fn $check() {
                    super::$check(super::ShellId::Bash);
                }
            )+
        }

        mod from_zsh {
            $(
                #[test]
                fn $check() {
                    super::$check(super::ShellId::Zsh);
                }
            )+
        }
    };
}

from_every_shell! {
    the_command_line_follows_to_a_server_and_comes_back,
}

fn prepare(home: &Path) {
    ssh_stand_in::install(home);
    let web1 = Server {
        password: "open sesame",
        ..Server::with_shell("web1", ZSH)
    };
    ssh_stand_in::add_server(home, &web1);
    ssh_stand_in::add_server(home, &Server::with_shell("web2", BASH));
    ssh_stand_in::add_router(home);
}

fn local_pane(shell: ShellId) -> PaneTester {
    let tester = PaneTester::start(Plan {
        prepare_home: prepare,
        ..Plan::for_shell(shell)
    });
    tester.wait_for_command_line();
    tester
}

fn the_command_line_follows_to_a_server_and_comes_back(shell: ShellId) {
    let tester = local_pane(shell);
    tester.enter("ssh web1");
    tester.wait_for_output("password:");
    assert!(tester.activity().is_running());
    tester.enter("open sesame");
    wait_for_server(&tester, Some("web1"));
    assert_eq!(tester.activity(), PaneActivity::WaitingForCommand);
    assert!(tester.command_line().starts_with("web1 ~"));
    tester.run("web1-alias");
    assert!(tester.output().contains("\nfrom web1\n"));
    tester.enter("exit 3");
    wait_for_server(&tester, None);
    assert_eq!(
        tester.finished_commands().pop().unwrap().exit_status,
        ExitStatus(3)
    );
    tester.run("near-alias");
    assert!(
        tester.output().contains("\nfrom here\n"),
        "{}",
        tester.output()
    );
}
