#[cfg(windows)]
use std::process::{Child, Command, Stdio};

use omegaterm_engine::shells::program_environment::environment_of;

const PLANTED_NAME: &str = "OMEGA_PLANTED_FOLDER";

#[cfg(windows)]
struct WaitingProgram(Child);

#[cfg(windows)]
impl WaitingProgram {
    fn start_with(value: &str) -> Self {
        let process = Command::new("cmd")
            .arg("/K")
            .env(PLANTED_NAME, value)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        Self(process)
    }
}

#[cfg(windows)]
impl Drop for WaitingProgram {
    fn drop(&mut self) {
        self.0.kill().unwrap();
        self.0.wait().unwrap();
    }
}

#[cfg(windows)]
#[test]
fn the_variables_of_another_program_are_read() {
    let program = WaitingProgram::start_with("a planted value");

    let variables = environment_of(Some(program.0.id()));

    let planted = variables.get(PLANTED_NAME).map(String::as_str);
    assert_eq!(planted, Some("a planted value"));
}

#[test]
fn our_own_variables_count_when_there_is_no_other_program() {
    let variables = environment_of(None);

    assert!(!variables.contains_key(PLANTED_NAME));
    let has_path = variables
        .keys()
        .any(|name| name.eq_ignore_ascii_case("PATH"));
    assert!(has_path);
}
