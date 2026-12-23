use std::fs;
use std::time::Duration;

use omegaterm_engine::agents::rules::{RuleFolders, RuleLibrary};
use omegaterm_engine::contract::activity::ExitStatus;
use omegaterm_engine::contract::agents::{AgentStatus, Percentage, Progress, ProgressKind};
use tempfile::TempDir;

use super::stage::{
    APP_IN_BACKGROUND, IN_ANOTHER_TAB, LOOK_TIME, ON_SCREEN, Stage, built_in_catalogue,
    built_in_library,
};

const WORKING: &str = include_str!("screens/claude-working.txt");
const ASKING: &str = include_str!("screens/claude-asking.txt");
const IDLE: &str = include_str!("screens/claude-idle.txt");
const UNRECOGNISED: &str = include_str!("screens/claude-unrecognised.txt");

const SUCCESS: i32 = 0;
const ERROR: i32 = 1;
const KILLED: i32 = 137;
const TIME_TO_REACT: Duration = Duration::from_secs(2);
const TIME_UNTIL_MAY_BE_WAITING: Duration = Duration::from_secs(10);
const A_MOMENT: Duration = Duration::from_millis(10);
const FIVE_SECONDS: Duration = Duration::from_secs(5);

fn claude_at_work() -> Stage {
    let mut stage = Stage::with_agent("claude");
    stage.show(WORKING);
    assert_eq!(stage.status(), Some(AgentStatus::Working));
    stage
}

fn hidden_claude_at_work() -> Stage {
    let mut stage = claude_at_work();
    stage.look_from(IN_ANOTHER_TAB);
    stage
}

#[test]
fn one_session_goes_through_all_seven_statuses() {
    let mut stage = Stage::with_agent("claude");
    assert_eq!(stage.status(), Some(AgentStatus::Idle));

    stage.show(WORKING);
    assert_eq!(stage.status(), Some(AgentStatus::Working));

    stage.show(ASKING);
    assert_eq!(stage.status(), Some(AgentStatus::NeedsYou));

    stage.show(WORKING);
    stage.press_interrupt_key();
    stage.show(IDLE);
    assert_eq!(stage.status(), Some(AgentStatus::Stopped));

    stage.wait(TIME_TO_REACT);
    stage.show(WORKING);
    stage.look_from(IN_ANOTHER_TAB);
    stage.wait(TIME_TO_REACT);
    stage.show(IDLE);
    assert_eq!(stage.status(), Some(AgentStatus::Done));

    stage.look_from(ON_SCREEN);
    assert_eq!(stage.status(), Some(AgentStatus::Idle));

    stage.show(UNRECOGNISED);
    stage.wait(TIME_UNTIL_MAY_BE_WAITING);
    assert_eq!(stage.status(), Some(AgentStatus::MayBeWaiting));

    stage.end_command(ERROR);
    assert_eq!(stage.status(), Some(AgentStatus::Failed));
}

#[test]
fn work_that_ends_in_sight_is_idle() {
    let mut stage = claude_at_work();

    stage.show(IDLE);
    assert_eq!(stage.status(), Some(AgentStatus::Idle));
}

#[test]
fn work_that_ends_behind_another_app_is_done_until_it_is_seen() {
    let mut stage = claude_at_work();
    stage.look_from(APP_IN_BACKGROUND);

    stage.show(IDLE);
    assert_eq!(stage.status(), Some(AgentStatus::Done));

    stage.wait(TIME_UNTIL_MAY_BE_WAITING);
    assert_eq!(stage.status(), Some(AgentStatus::Done));

    stage.look_from(ON_SCREEN);
    assert_eq!(stage.status(), Some(AgentStatus::Idle));
}

#[test]
fn an_agent_that_never_worked_is_not_done() {
    let mut stage = Stage::with_agent("claude");
    stage.look_from(IN_ANOTHER_TAB);

    stage.show(IDLE);
    assert_eq!(stage.status(), Some(AgentStatus::Idle));
}

#[test]
fn work_counts_as_stopped_up_to_two_seconds_after_the_key() {
    let mut just_in_time = hidden_claude_at_work();
    just_in_time.press_interrupt_key();
    just_in_time.wait(TIME_TO_REACT);
    just_in_time.show(IDLE);
    assert_eq!(just_in_time.status(), Some(AgentStatus::Stopped));

    let mut too_late = hidden_claude_at_work();
    too_late.press_interrupt_key();
    too_late.wait(TIME_TO_REACT + A_MOMENT);
    too_late.show(IDLE);
    assert_eq!(too_late.status(), Some(AgentStatus::Done));
}

#[test]
fn a_stopped_agent_stays_stopped_until_it_works_again() {
    let mut stage = claude_at_work();
    stage.press_interrupt_key();
    stage.show(IDLE);
    stage.wait(FIVE_SECONDS);
    stage.show(&format!("{IDLE}\n"));
    assert_eq!(stage.status(), Some(AgentStatus::Stopped));

    stage.show(WORKING);
    assert_eq!(stage.status(), Some(AgentStatus::Working));
}

#[test]
fn a_program_that_ends_with_an_error_or_is_killed_has_failed() {
    for exit_status in [ERROR, KILLED] {
        let mut stage = claude_at_work();
        stage.end_command(exit_status);
        assert_eq!(stage.status(), Some(AgentStatus::Failed));

        stage.wait(TIME_UNTIL_MAY_BE_WAITING);
        assert_eq!(stage.status(), Some(AgentStatus::Failed));
    }
}

#[test]
fn an_error_after_the_interrupt_key_has_also_failed() {
    let mut stage = claude_at_work();
    stage.press_interrupt_key();
    stage.end_command(ERROR);

    assert_eq!(stage.status(), Some(AgentStatus::Failed));
}

#[test]
fn a_failure_clears_when_the_next_command_starts() {
    let mut stage = claude_at_work();
    stage.end_command(ERROR);
    stage.wait(LOOK_TIME);

    stage.start_command("ls");
    assert_eq!(stage.reports.last(), Some(&None));
}

#[test]
fn the_status_disappears_when_the_program_ends_well() {
    let mut stage = claude_at_work();
    stage.end_command(SUCCESS);

    assert_eq!(stage.reports.last(), Some(&None));
}

#[test]
fn an_agent_started_again_at_once_is_a_new_one() {
    let mut stage = claude_at_work();
    stage.end_command(SUCCESS);
    stage.wait(A_MOMENT);
    stage.start_command("claude");
    stage.wait(LOOK_TIME);

    let report = stage.report().unwrap();
    assert_eq!(report.agent.id.0, "claude");
    assert_eq!(report.status, AgentStatus::Working);
}

#[test]
fn a_different_agent_replaces_the_one_before() {
    let mut stage = claude_at_work();
    stage.start_program("codex");
    stage.wait(LOOK_TIME);

    assert_eq!(stage.report().unwrap().agent.id.0, "codex");
}

#[test]
fn an_unrecognised_screen_keeps_the_status_for_ten_seconds() {
    let mut stage = claude_at_work();
    stage.show(UNRECOGNISED);
    stage.wait(TIME_UNTIL_MAY_BE_WAITING - LOOK_TIME);
    assert_eq!(stage.status(), Some(AgentStatus::Working));

    stage.wait(LOOK_TIME);
    assert_eq!(stage.status(), Some(AgentStatus::MayBeWaiting));
}

#[test]
fn a_changing_screen_never_counts_as_waiting() {
    let mut stage = claude_at_work();
    for step in 0..4 {
        stage.print(&format!("{UNRECOGNISED}\nstep {step}"));
        stage.wait(FIVE_SECONDS);
        assert_eq!(stage.status(), Some(AgentStatus::Working));
    }
}

#[test]
fn an_agent_that_may_be_waiting_works_again_when_its_screen_changes() {
    let mut stage = claude_at_work();
    stage.show(UNRECOGNISED);
    stage.wait(TIME_UNTIL_MAY_BE_WAITING);
    assert_eq!(stage.status(), Some(AgentStatus::MayBeWaiting));

    stage.show(&format!("{UNRECOGNISED}\nmore"));
    assert_eq!(stage.status(), Some(AgentStatus::Working));
}

#[test]
fn a_title_that_moves_does_not_hide_a_still_screen() {
    let mut stage = Stage::with_agent("claude");
    stage.show(UNRECOGNISED);
    stage.wait(FIVE_SECONDS);
    stage.facts.screen.title = "another title".into();
    stage.facts.screen.last_output = Some(stage.now());
    stage.update();
    stage.wait(FIVE_SECONDS);

    assert_eq!(stage.status(), Some(AgentStatus::MayBeWaiting));
}

#[test]
fn the_time_of_a_status_is_when_it_began() {
    let mut stage = claude_at_work();
    let began = stage.report().unwrap().status_since;
    stage.show(&format!("{WORKING}\n"));
    assert_eq!(stage.report().unwrap().status_since, began);

    let before_question = stage.now();
    stage.show(ASKING);
    assert!(stage.report().unwrap().status_since > before_question);
}

#[test]
fn the_title_without_its_spinner_is_the_current_action() {
    let mut stage = claude_at_work();
    stage.facts.screen.title = "⠐ Add a parser test".into();
    stage.update();
    let action = stage.report().unwrap().current_action.as_deref();
    assert_eq!(action, Some("Add a parser test"));

    stage.facts.screen.title = "✳".into();
    stage.update();
    assert_eq!(stage.report().unwrap().current_action, None);
}

#[test]
fn progress_gives_a_percentage_while_the_agent_runs() {
    let mut stage = claude_at_work();
    let percentage = Some(Percentage::limited(40));
    stage.facts.screen.progress = Some(Progress {
        kind: ProgressKind::Normal,
        percentage,
    });
    stage.update();
    assert_eq!(stage.report().unwrap().percentage, percentage);

    stage.end_command(ERROR);
    assert_eq!(stage.report().unwrap().percentage, None);
}

#[test]
fn an_agent_that_the_person_ends_with_control_c_has_stopped() {
    let mut stage = claude_at_work();
    stage.press_control_c();
    stage.wait(LOOK_TIME);
    stage.look_from(IN_ANOTHER_TAB);
    stage.end_command(ERROR);

    assert_eq!(stage.status(), Some(AgentStatus::Stopped));
    assert!(stage.notices.is_empty());
}

#[test]
fn an_error_long_after_control_c_or_after_escape_is_a_failure() {
    let mut stage = claude_at_work();
    stage.press_control_c();
    stage.wait(FIVE_SECONDS + LOOK_TIME);
    stage.end_command(ERROR);
    assert_eq!(stage.status(), Some(AgentStatus::Failed));

    let mut stage = claude_at_work();
    stage.press_interrupt_key();
    stage.end_command(ERROR);
    assert_eq!(stage.status(), Some(AgentStatus::Failed));
}

#[test]
fn an_agent_that_ends_without_a_known_status_shows_that_it_stopped() {
    let mut stage = claude_at_work();
    stage.look_from(IN_ANOTHER_TAB);
    stage.end_command_without_status();
    assert_eq!(stage.status(), Some(AgentStatus::Stopped));
    assert!(stage.notices.is_empty());

    stage.start_command("ls");
    assert_eq!(stage.reports.last(), Some(&None));
}

#[test]
fn the_status_of_the_program_counts_when_the_shell_gives_none() {
    let mut stage = claude_at_work();
    stage.program_ends_with(ERROR);
    stage.end_command_without_status();
    assert_eq!(stage.status(), Some(AgentStatus::Failed));

    let mut stage = claude_at_work();
    stage.program_ends_with(SUCCESS);
    stage.end_command_without_status();
    assert_eq!(stage.reports.last(), Some(&None));
}

#[test]
fn an_unchanged_agent_is_reported_once() {
    let mut stage = claude_at_work();
    let reports_before = stage.reports.len();
    stage.wait(FIVE_SECONDS);

    assert_eq!(stage.reports.len(), reports_before);
}

#[test]
fn new_rules_read_the_screen_again() {
    let mut stage = claude_at_work();
    let catalogue = built_in_catalogue();
    let folder = TempDir::new().unwrap();
    let own_rules = "id = 'claude'\n[[rules]]\nid = 'any'\nstate = 'blocked'\nregex = ['.']";
    fs::write(folder.path().join("claude.toml"), own_rules).unwrap();
    let folders = RuleFolders {
        built_in: folder.path().into(),
        downloaded: "missing".into(),
        own: "missing".into(),
    };
    let library = RuleLibrary::load(&catalogue, &folders);

    stage.tracker.use_library(library);
    stage.wait(LOOK_TIME);
    assert_eq!(stage.status(), Some(AgentStatus::NeedsYou));

    stage.tracker.use_library(built_in_library(&catalogue));
    stage.wait(LOOK_TIME);
    assert_eq!(stage.status(), Some(AgentStatus::Working));
}

#[test]
fn an_agent_without_command_messages_is_found_by_its_foreground_program() {
    let mut stage = Stage::new();
    stage.facts.processes.foreground_group = Some(200);
    stage.start_program("claude");
    stage.wait(LOOK_TIME);
    assert_eq!(stage.status(), Some(AgentStatus::Idle));

    stage.end_program();
    stage.facts.processes.foreground_group = stage.facts.processes.shell;
    stage.facts.command.last_exit_status = Some(ExitStatus(SUCCESS));
    stage.update();
    assert_eq!(stage.reports.last(), Some(&None));
}
