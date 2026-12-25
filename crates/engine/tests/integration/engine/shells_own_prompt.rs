use std::fs;

use omegaterm_engine::contract::shells::ShellId;

use super::pane_tester::{PaneTester, Plan, usual_settings};

fn plan() -> Plan {
    let mut settings = usual_settings();
    settings.general.shell_prompt = true;
    Plan {
        settings,
        prepare_home: |home| {
            fs::write(home.join(".zshrc"), "PROMPT='%F{red}mine:%1~%f> '\n").unwrap();
        },
        ..Plan::for_shell(ShellId::Zsh)
    }
}

#[test]
fn the_shells_own_prompt_replaces_the_usual_one() {
    let tester = PaneTester::start(plan());
    tester.wait_for_command_line();
    assert!(tester.command_line().starts_with("mine:~>"));
    assert!(tester.has_command_line_colour("mine:~", "red"));
    tester.run("echo shown");
    assert!(tester.output().starts_with("mine:~> echo shown\nshown\n"));
}

#[test]
fn the_prompt_changes_with_the_setting() {
    let tester = PaneTester::start(plan());
    tester.run("echo one");
    tester.engine.use_settings(usual_settings());
    tester.run("echo two");
    tester.run("echo three");
    assert!(tester.output().contains("~\n❯ echo three\nthree\n"));
}
