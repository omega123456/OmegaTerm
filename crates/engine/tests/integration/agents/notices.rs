use std::time::{Duration, SystemTime};

use omegaterm_engine::contract::agents::{PanePlace, PaneVisibility};
use omegaterm_engine::contract::notices::{Notice, NoticeEvent, NoticeKind, NoticeRequest};

use super::stage::{APP_IN_BACKGROUND, IN_ANOTHER_TAB, ON_SCREEN, Stage};

const WORKING: &str = include_str!("screens/claude-working.txt");
const ASKING: &str = include_str!("screens/claude-asking.txt");
const IDLE: &str = include_str!("screens/claude-idle.txt");
const UNRECOGNISED: &str = include_str!("screens/claude-unrecognised.txt");

const TIME_UNTIL_MAY_BE_WAITING: Duration = Duration::from_secs(10);
const ERROR: i32 = 1;
const HIDDEN: [PaneVisibility; 2] = [IN_ANOTHER_TAB, APP_IN_BACKGROUND];

fn claude_at_work(visibility: PaneVisibility) -> Stage {
    let mut stage = Stage::with_agent("claude");
    stage.look_from(visibility);
    stage.show(WORKING);
    stage
}

fn created_notices(stage: &Stage) -> Vec<&Notice> {
    stage
        .notices
        .iter()
        .filter_map(|event| match event {
            NoticeEvent::Created(notice) => Some(notice),
            _ => None,
        })
        .collect()
}

#[track_caller]
fn assert_one_notice(stage: &Stage, kind: NoticeKind) {
    let notices = created_notices(stage);
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].kind, kind);
    assert_eq!(notices[0].is_read, !kind.asks_for_attention());
}

#[test]
fn a_question_in_a_hidden_pane_creates_an_unread_notice() {
    for visibility in HIDDEN {
        let mut stage = claude_at_work(visibility);
        stage.show(ASKING);
        assert_one_notice(&stage, NoticeKind::NeedsYou);
    }
}

#[test]
fn finished_work_in_a_hidden_pane_creates_an_unread_notice() {
    for visibility in HIDDEN {
        let mut stage = claude_at_work(visibility);
        stage.show(IDLE);
        assert_one_notice(&stage, NoticeKind::Done);
    }
}

#[test]
fn a_failure_in_a_hidden_pane_creates_an_unread_notice() {
    for visibility in HIDDEN {
        let mut stage = claude_at_work(visibility);
        stage.end_command(ERROR);
        assert_one_notice(&stage, NoticeKind::Failed);
    }
}

#[test]
fn an_agent_that_may_be_waiting_in_a_hidden_pane_creates_a_read_notice() {
    for visibility in HIDDEN {
        let mut stage = claude_at_work(visibility);
        stage.show(UNRECOGNISED);
        stage.wait(TIME_UNTIL_MAY_BE_WAITING);
        assert_one_notice(&stage, NoticeKind::MayBeWaiting);
    }
}

#[test]
fn nothing_in_a_visible_pane_creates_a_notice() {
    let mut stage = claude_at_work(ON_SCREEN);
    stage.show(ASKING);
    stage.show(IDLE);
    stage.show(UNRECOGNISED);
    stage.wait(TIME_UNTIL_MAY_BE_WAITING);
    stage.end_command(ERROR);

    assert_eq!(stage.notices, []);
}

#[test]
fn working_idle_and_stopped_create_no_notice() {
    let mut stage = claude_at_work(IN_ANOTHER_TAB);
    stage.press_interrupt_key();
    stage.show(IDLE);

    assert_eq!(stage.notices, []);
}

#[test]
fn a_notice_names_the_agent_and_its_place_and_time_but_never_the_screen() {
    let mut stage = claude_at_work(IN_ANOTHER_TAB);
    let place = PanePlace {
        tab_name: "Parser".into(),
        project: Some("omegaTerm".into()),
        branch: Some("main".into()),
    };
    stage.facts.place = place.clone();
    stage.facts.screen.title = "✳ A secret title".into();
    stage.show(ASKING);

    let expected = Notice {
        pane: stage.facts.pane,
        kind: NoticeKind::NeedsYou,
        agent: stage.report().unwrap().agent.clone(),
        place,
        created: SystemTime::UNIX_EPOCH,
        is_read: false,
    };
    assert_eq!(stage.notices, [NoticeEvent::Created(expected)]);
}

#[test]
fn the_same_question_creates_one_notice() {
    let mut stage = claude_at_work(IN_ANOTHER_TAB);
    stage.show(ASKING);
    stage.show(&format!("{ASKING}\n"));

    assert_one_notice(&stage, NoticeKind::NeedsYou);
}

#[test]
fn a_newer_notice_replaces_the_one_of_the_same_pane() {
    let mut stage = claude_at_work(IN_ANOTHER_TAB);
    stage.show(ASKING);
    stage.end_command(ERROR);
    let kinds: Vec<NoticeKind> = created_notices(&stage)
        .iter()
        .map(|notice| notice.kind)
        .collect();
    assert_eq!(kinds, [NoticeKind::NeedsYou, NoticeKind::Failed]);

    stage.notices.clear();
    stage.close_pane();
    assert_eq!(stage.notices, [NoticeEvent::Removed(stage.facts.pane)]);
}

#[test]
fn seeing_the_pane_marks_its_notice_as_read_once() {
    let mut stage = claude_at_work(APP_IN_BACKGROUND);
    stage.show(ASKING);
    stage.notices.clear();

    stage.look_from(ON_SCREEN);
    stage.update();
    assert_eq!(stage.notices, [NoticeEvent::Read(stage.facts.pane)]);
}

#[test]
fn one_notice_can_be_marked_as_read_once() {
    let mut stage = claude_at_work(IN_ANOTHER_TAB);
    let pane = stage.facts.pane;
    let mark_read = NoticeRequest::MarkRead(pane);
    assert_eq!(stage.tracker.answer(mark_read), None);

    stage.show(ASKING);
    let first_answer = stage.tracker.answer(mark_read);
    assert_eq!(first_answer, Some(NoticeEvent::Read(pane)));
    assert_eq!(stage.tracker.answer(mark_read), None);
}

#[test]
fn all_notices_can_be_marked_as_read_once() {
    let mut stage = claude_at_work(IN_ANOTHER_TAB);
    stage.show(ASKING);

    let first_answer = stage.tracker.answer(NoticeRequest::MarkAllRead);
    assert_eq!(first_answer, Some(NoticeEvent::AllRead));
    assert_eq!(stage.tracker.answer(NoticeRequest::MarkAllRead), None);
}

#[test]
fn a_closed_pane_without_a_notice_removes_nothing() {
    let mut stage = claude_at_work(IN_ANOTHER_TAB);
    stage.close_pane();

    assert_eq!(stage.notices, []);
}
