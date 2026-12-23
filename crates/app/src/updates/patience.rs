use std::thread;
use std::time::{Duration, Instant};

const LONGEST_TIME: Duration = Duration::from_secs(20);
const TIME_BETWEEN_ATTEMPTS: Duration = Duration::from_millis(50);

pub fn keep_trying<Answer, Problem>(
    mut attempt: impl FnMut() -> Result<Answer, Problem>,
) -> Result<Answer, Problem> {
    let give_up = Instant::now() + LONGEST_TIME;
    loop {
        let answer = attempt();
        if answer.is_ok() || Instant::now() >= give_up {
            return answer;
        }
        thread::sleep(TIME_BETWEEN_ATTEMPTS);
    }
}
