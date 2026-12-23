use std::fs;
use std::time::{Duration, Instant};

use omegaterm_engine::contract::shells::{Platform, ShellId};

use super::pane_tester::{PaneTester, Plan};

const LONGEST_KEY_DELAY: Duration = Duration::from_millis(50);

struct HeavyPrinter {
    file: &'static str,
    program: &'static str,
    command: &'static str,
}

#[cfg(unix)]
const PRINTER: HeavyPrinter = HeavyPrinter {
    file: "print.py",
    program: r"
import os, threading, tty
tty.setcbreak(0)
def listen():
    os.read(0, 1)
    open('arrived', 'w').close()
threading.Thread(target=listen, daemon=True).start()
for number in range(100_000): print('line', number, 'of the heavy output')
print('all printed')
",
    command: "/usr/bin/python3 print.py",
};

#[cfg(windows)]
const PRINTER: HeavyPrinter = HeavyPrinter {
    file: "print.ps1",
    program: r#"
$arrived = Join-Path $PWD.Path 'arrived'
foreach ($number in 1..100000) {
    [Console]::WriteLine("line $number of the heavy output")
    if ([Console]::KeyAvailable) {
        [IO.File]::WriteAllText($arrived, '')
        break
    }
}
[Console]::WriteLine('all printed')
"#,
    command: "Get-Content -Raw print.ps1 | Invoke-Expression",
};

#[test]
fn a_key_reaches_the_program_while_100_000_lines_are_printed() {
    let shell = ShellId::system_default(Platform::current());
    let tester = PaneTester::start(Plan::for_shell(shell));
    tester.wait_for_command_line();
    fs::write(tester.home.join(PRINTER.file), PRINTER.program).unwrap();
    tester.enter(PRINTER.command);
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
