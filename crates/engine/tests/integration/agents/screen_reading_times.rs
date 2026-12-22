use std::time::Duration;

use omegaterm_engine::contract::agents::AgentStatus;

use super::stage::{LOOK_TIME, Stage};

const WORKING: &str = include_str!("screens/claude-working.txt");
const ASKING: &str = include_str!("screens/claude-asking.txt");

const QUIET_TIME: Duration = Duration::from_millis(100);
const LONGEST_WAIT: Duration = Duration::from_millis(250);
const A_MILLISECOND: Duration = Duration::from_millis(1);
const TIME_BETWEEN_OUTPUTS: Duration = Duration::from_millis(50);
const OUTPUTS_BEFORE_LONGEST_WAIT: u32 = 5;
const READINGS_IN_ONE_SECOND: usize = 4;
const OUTPUTS_IN_ONE_SECOND: usize = 20;
const SECONDS_OF_STILLNESS: usize = 5;

fn claude_at_work() -> Stage {
    let mut stage = Stage::with_agent("claude");
    stage.show(WORKING);
    stage
}

#[test]
fn the_screen_is_read_after_a_tenth_of_a_second_without_output() {
    let mut stage = claude_at_work();
    stage.print(ASKING);

    stage.wait(QUIET_TIME - A_MILLISECOND);
    assert_eq!(stage.status(), Some(AgentStatus::Working));

    stage.wait(A_MILLISECOND);
    assert_eq!(stage.status(), Some(AgentStatus::NeedsYou));
}

#[test]
fn the_screen_is_read_after_a_quarter_of_a_second_when_output_does_not_pause() {
    let mut stage = claude_at_work();
    for _ in 0..OUTPUTS_BEFORE_LONGEST_WAIT {
        assert_eq!(stage.status(), Some(AgentStatus::Working));
        stage.print(ASKING);
        stage.wait(TIME_BETWEEN_OUTPUTS);
    }

    assert_eq!(stage.status(), Some(AgentStatus::NeedsYou));
}

#[test]
fn the_screen_is_read_at_most_four_times_a_second() {
    let mut stage = claude_at_work();
    let reports_before = stage.reports.len();
    let screens = [ASKING, WORKING].into_iter().cycle();
    for screen in screens.take(OUTPUTS_IN_ONE_SECOND) {
        stage.print(screen);
        stage.wait(TIME_BETWEEN_OUTPUTS);
    }

    let reports_in_one_second = stage.reports.len() - reports_before;
    assert!(reports_in_one_second > 0);
    assert!(reports_in_one_second <= READINGS_IN_ONE_SECOND);
}

#[test]
fn two_readings_are_a_quarter_of_a_second_apart_even_after_a_pause() {
    let mut stage = claude_at_work();
    stage.print(ASKING);
    stage.wait(QUIET_TIME);
    assert_eq!(stage.status(), Some(AgentStatus::NeedsYou));

    stage.print(WORKING);
    stage.wait(LONGEST_WAIT - A_MILLISECOND);
    assert_eq!(stage.status(), Some(AgentStatus::NeedsYou));

    stage.wait(A_MILLISECOND);
    assert_eq!(stage.status(), Some(AgentStatus::Working));
}

#[test]
fn a_still_screen_is_not_read_again() {
    let mut stage = claude_at_work();
    for _ in 0..SECONDS_OF_STILLNESS {
        let pass = stage.next_update.unwrap();
        stage.wait(pass - stage.now());
        assert_eq!(stage.next_update, Some(pass + LOOK_TIME));
    }
}
