use omegaterm_engine::contract::shells::ShellId;

use super::pane_tester::{PaneTester, Plan};

fn trial(shell: ShellId) {
    let tester = PaneTester::start(Plan::for_shell(shell));
    for command in [
        "echo hello; (exit 7)",
        "cd /usr; printf foo",
        "for n in 1 2; do\n\techo \"line $n\"\ndone",
        "echo )",
        "echo 'árvíz 日本'",
    ] {
        println!("{:?}", tester.run(command));
        println!("{}|{}", tester.output(), tester.command_line());
    }
    tester.enter("echo \"unfin");
    std::thread::sleep(std::time::Duration::from_millis(300));
    println!("{}|{}", tester.output(), tester.command_line());
}

#[test]
fn runs_a_command() {
    trial(ShellId::Zsh);
}
#[test]
fn runs_a_command_b() {
    trial(ShellId::Bash);
}
