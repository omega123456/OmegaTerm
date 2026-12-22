use std::time::Duration;

use omegaterm_engine::contract::agents::AgentStatus;

use super::stage::{IN_ANOTHER_TAB, Stage};

const LONGER_THAN_ANY_DEADLINE: Duration = Duration::from_secs(15);
const JUST_BEFORE_THE_DEADLINE: Duration = Duration::from_millis(8900);
const THE_REST: Duration = Duration::from_millis(100);

const NO_TITLE: &str = "";

struct Sample {
    program: &'static str,
    title: &'static str,
    screen: &'static str,
}

impl Sample {
    fn status(&self) -> Option<AgentStatus> {
        let mut stage = Stage::with_agent(self.program);
        stage.facts.screen.title = self.title.into();
        stage.show(self.screen);
        stage.status()
    }
}

#[test]
fn claude_code_screens_are_recognised() {
    let sample = |title, screen| Sample {
        program: "claude",
        title,
        screen,
    };

    let working = sample(
        "⠐ Add a parser test",
        include_str!("screens/claude-working.txt"),
    );
    assert_eq!(working.status(), Some(AgentStatus::Working));

    let working_without_title = sample(NO_TITLE, include_str!("screens/claude-working.txt"));
    assert_eq!(working_without_title.status(), Some(AgentStatus::Working));

    let asking = sample(
        "✳ Add a parser test",
        include_str!("screens/claude-asking.txt"),
    );
    assert_eq!(asking.status(), Some(AgentStatus::NeedsYou));

    let idle = sample(
        "✳ Add a parser test",
        include_str!("screens/claude-idle.txt"),
    );
    assert_eq!(idle.status(), Some(AgentStatus::Idle));
}

#[test]
fn codex_screens_are_recognised() {
    let sample = |title, screen| Sample {
        program: "codex",
        title,
        screen,
    };

    let working = sample("⠹ parser", include_str!("screens/codex-working.txt"));
    assert_eq!(working.status(), Some(AgentStatus::Working));

    let working_without_title = sample(NO_TITLE, include_str!("screens/codex-working.txt"));
    assert_eq!(working_without_title.status(), Some(AgentStatus::Working));

    let asking = sample("parser", include_str!("screens/codex-asking.txt"));
    assert_eq!(asking.status(), Some(AgentStatus::NeedsYou));

    let idle = sample("parser", include_str!("screens/codex-idle.txt"));
    assert_eq!(idle.status(), Some(AgentStatus::Idle));
}

#[test]
fn gemini_screens_are_recognised() {
    let sample = |screen| Sample {
        program: "gemini",
        title: NO_TITLE,
        screen,
    };

    let working = sample(include_str!("screens/gemini-working.txt"));
    assert_eq!(working.status(), Some(AgentStatus::Working));

    let asking = sample(include_str!("screens/gemini-asking.txt"));
    assert_eq!(asking.status(), Some(AgentStatus::NeedsYou));

    let idle = sample(include_str!("screens/gemini-idle.txt"));
    assert_eq!(idle.status(), Some(AgentStatus::Idle));
}

#[test]
fn claude_code_may_be_waiting_after_ten_still_seconds_and_not_before() {
    let mut stage = Stage::with_agent("claude");
    stage.show(include_str!("screens/claude-unrecognised.txt"));

    stage.wait(JUST_BEFORE_THE_DEADLINE);
    assert_eq!(stage.status(), Some(AgentStatus::Idle));

    stage.wait(THE_REST + THE_REST);
    assert_eq!(stage.status(), Some(AgentStatus::MayBeWaiting));
}

#[test]
fn codex_may_be_waiting_at_an_unrecognised_screen() {
    let mut stage = Stage::with_agent("codex");
    stage.show(include_str!("screens/codex-unrecognised.txt"));

    stage.wait(LONGER_THAN_ANY_DEADLINE);
    assert_eq!(stage.status(), Some(AgentStatus::MayBeWaiting));
}

#[test]
fn gemini_is_idle_at_an_unrecognised_screen_however_long_it_stands() {
    let mut stage = Stage::with_agent("gemini");
    stage.look_from(IN_ANOTHER_TAB);
    stage.show(include_str!("screens/gemini-unrecognised.txt"));
    assert_eq!(stage.status(), Some(AgentStatus::Idle));

    stage.wait(LONGER_THAN_ANY_DEADLINE);
    assert_eq!(stage.status(), Some(AgentStatus::Idle));
    assert_eq!(stage.notices, []);
}
