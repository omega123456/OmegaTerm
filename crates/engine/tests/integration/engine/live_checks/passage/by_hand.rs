use std::io::{IsTerminal as _, Read as _, Write as _, stdin, stdout};
use std::thread;
use std::time::Duration;

use crossbeam_channel::{Receiver, unbounded};

use super::trial::{self, Patience, Person, Route, passed_text};
use super::typing_mode::TypingMode;
use super::{SERVER_VARIABLE, route_to_server};

const WAIT_FOR_THE_PERSON: Patience = Patience {
    login: None,
    answer: Duration::from_secs(15),
};
const KEYS_AT_ONCE: usize = 1024;

#[test]
#[ignore = "a person starts it with: pnpm check:ssh <server>"]
fn a_person_answers_the_login_questions() {
    let server = std::env::var(SERVER_VARIABLE)
        .unwrap_or_else(|_| panic!("{SERVER_VARIABLE} names no server"));
    assert!(stdin().is_terminal(), "start this in a normal terminal");
    println!("\nAnswer the questions of ssh. The rest runs by itself. Ctrl+C stops the trial.\n");
    let result = {
        let _typing_mode = TypingMode::without_echo();
        trial::run(Route {
            patience: WAIT_FOR_THE_PERSON,
            person: Person {
                typed: typed_keys(),
                show: show_at_once,
            },
            ..route_to_server(&[], &server)
        })
    };
    match result {
        Ok(differences) if differences.is_empty() => {
            println!("\nPASSED: {}.\n", passed_text());
        }
        Ok(differences) => {
            println!("\nFAILED:\n- {}\n", differences.join("\n- "));
            panic!("something arrived changed");
        }
        Err(interruption) => {
            println!("\nNOT TRIED: the other side never announced itself, and {interruption}.");
            println!("If you were already logged in, its hidden message didn't get through.\n");
            panic!("the trial didn't begin");
        }
    }
}

fn typed_keys() -> Receiver<Vec<u8>> {
    let (sender, typed) = unbounded();
    thread::spawn(move || {
        let mut keys = [0; KEYS_AT_ONCE];
        while let Ok(count @ 1..) = stdin().read(&mut keys) {
            let _ = sender.send(keys[..count].to_vec());
        }
    });
    typed
}

fn show_at_once(text: &str) {
    print!("{text}");
    let _ = stdout().flush();
}
