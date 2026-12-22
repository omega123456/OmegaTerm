use std::fs;
use std::time::{Duration, Instant};

use omegaterm_engine::contract::shells::{Platform, ShellId};

use super::pane_tester::{PaneTester, Plan};

const LONGEST_KEY_DELAY: Duration = Duration::from_millis(50);
const LINES: usize = 100_000;

#[cfg(unix)]
#[test]
fn a_key_reaches_the_program_while_100_000_lines_are_printed() {
    let tester = PaneTester::start(Plan::for_shell(ShellId::Zsh));
    tester.wait_for_command_line();
    let program = format!(
        "import os, sys, time, threading, tty\n\
         tty.setcbreak(0)\n\
         def listen():\n\
         \x20   os.read(0, 1)\n\
         \x20   open('arrived', 'w').write(repr(time.monotonic()))\n\
         threading.Thread(target=listen, daemon=True).start()\n\
         for number in range({LINES}): print('line', number, 'of the heavy output')\n\
         print('all printed')\n"
    );
    fs::write(tester.home.join("print.py"), program).unwrap();
    tester.enter("/usr/bin/python3 print.py");
    tester.wait_until("many lines are printed", |tester| {
        tester.snapshot().scroll.total_lines > 2_000
    });
    let is_still_printing = !tester.output().contains("all printed");
    let pressed = Instant::now();
    tester.type_text("x");
    tester.wait_until("the key has arrived", |tester| {
        tester.home.join("arrived").exists()
    });
    let delay = pressed.elapsed();
    println!("the key arrived after {delay:?}");
    assert!(is_still_printing);
    assert!(delay < LONGEST_KEY_DELAY, "{delay:?}");
    tester.wait_for_output("all printed");
}

#[test]
fn an_idle_pane_reports_nothing() {
    let shell = ShellId::system_default(Platform::current());
    let tester = PaneTester::start(Plan::for_shell(shell));
    tester.run("echo done");
    tester.wait_until_quiet();
    let events_before = tester.events().len();
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(tester.events().len(), events_before);
}
