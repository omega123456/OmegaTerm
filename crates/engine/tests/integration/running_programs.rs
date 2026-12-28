use std::process::Command;

pub fn is_running(program: &str) -> bool {
    let question = Command::new("/bin/kill").args(["-0", program]).output();
    question.unwrap().status.success()
}
