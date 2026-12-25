use std::time::{Duration, SystemTime};

use omegaterm_engine::contract::activity::{ExitStatus, FinishedCommand};
use omegaterm_engine::contract::agents::{PanePlace, PaneVisibility};
use omegaterm_engine::contract::notices::{CommandNotice, NoticeEvent, NoticeKind};

use super::stage::{APP_IN_BACKGROUND, IN_ANOTHER_TAB, LOOK_TIME, ON_SCREEN, Stage};

const BUILD_TIME: Duration = Duration::from_secs(128);
const TIME_SINCE_CONTROL_C: Duration = Duration::from_secs(1);

fn finished_build(exit_status: ExitStatus) -> FinishedCommand {
    FinishedCommand {
        text: Some("TOKEN=hunter2 cargo build --release".into()),
        exit_status,
        is_exit_status_known: true,
        duration: BUILD_TIME,
    }
}

fn building_in(visibility: PaneVisibility) -> Stage {
    let mut stage = Stage::new();
    stage.facts.visibility = visibility;
    stage.start_command("cargo");
    stage.wait(BUILD_TIME);
    stage
}

fn told_command(stage: &Stage) -> &CommandNotice {
    let [NoticeEvent::CommandEnded(notice)] = stage.notices.as_slice() else {
        panic!("expected one command notice, not {:?}", stage.notices);
    };
    notice
}

#[test]
fn a_command_that_ends_in_a_hidden_pane_creates_a_notice_without_its_arguments() {
    for visibility in [IN_ANOTHER_TAB, APP_IN_BACKGROUND] {
        let mut stage = building_in(visibility);
        let place = PanePlace {
            tab_name: "Parser".into(),
            project: None,
            branch: Some("main".into()),
        };
        stage.facts.place = place.clone();

        stage.finish_command(finished_build(ExitStatus(101)));

        let expected = CommandNotice {
            pane: stage.facts.pane,
            program: Some("cargo".into()),
            exit_status: Some(ExitStatus(101)),
            duration: BUILD_TIME,
            place,
            created: SystemTime::UNIX_EPOCH,
        };
        assert_eq!(*told_command(&stage), expected);
    }
}

#[test]
fn only_a_known_failure_counts_as_failed() {
    let kind_after = |finished: FinishedCommand| {
        let mut stage = building_in(IN_ANOTHER_TAB);
        stage.finish_command(finished);
        told_command(&stage).kind()
    };
    let unknown = FinishedCommand {
        is_exit_status_known: false,
        ..finished_build(ExitStatus::SUCCESS)
    };

    assert_eq!(
        kind_after(finished_build(ExitStatus(1))),
        NoticeKind::Failed
    );
    assert_eq!(
        kind_after(finished_build(ExitStatus::SUCCESS)),
        NoticeKind::Done
    );
    assert_eq!(kind_after(unknown), NoticeKind::Done);
}

#[test]
fn a_command_without_a_known_text_creates_a_notice_without_a_name() {
    let mut stage = building_in(IN_ANOTHER_TAB);

    stage.finish_command(FinishedCommand {
        text: None,
        ..finished_build(ExitStatus::SUCCESS)
    });

    assert_eq!(told_command(&stage).program, None);
}

#[test]
fn a_command_in_a_visible_pane_creates_no_notice_later_either() {
    let mut stage = building_in(ON_SCREEN);

    stage.finish_command(finished_build(ExitStatus::SUCCESS));
    stage.look_from(IN_ANOTHER_TAB);

    assert_eq!(stage.notices, []);
}

#[test]
fn a_command_that_the_person_just_stopped_creates_no_notice() {
    let mut stage = building_in(IN_ANOTHER_TAB);
    stage.press_control_c();
    stage.wait(TIME_SINCE_CONTROL_C);

    stage.finish_command(finished_build(ExitStatus(130)));

    assert_eq!(stage.notices, []);
}

#[test]
fn a_command_that_was_an_agent_creates_no_command_notice() {
    let mut stage = Stage::with_agent("claude");
    stage.facts.visibility = IN_ANOTHER_TAB;
    stage.wait(BUILD_TIME);
    stage.notices.clear();

    stage.finish_command(FinishedCommand {
        text: Some("claude".into()),
        ..finished_build(ExitStatus::SUCCESS)
    });

    let is_about_command = |event: &NoticeEvent| matches!(event, NoticeEvent::CommandEnded(_));
    assert!(!stage.notices.iter().any(is_about_command));
}

#[test]
fn a_command_after_an_agent_creates_a_notice() {
    let mut stage = Stage::with_agent("claude");
    stage.end_command(0);
    stage.wait(LOOK_TIME);
    stage.start_command("cargo");
    stage.look_from(IN_ANOTHER_TAB);
    stage.wait(BUILD_TIME);
    stage.notices.clear();

    stage.finish_command(finished_build(ExitStatus::SUCCESS));

    assert_eq!(told_command(&stage).kind(), NoticeKind::Done);
}

#[test]
fn seeing_the_pane_marks_a_command_notice_as_read() {
    let mut stage = building_in(IN_ANOTHER_TAB);
    stage.finish_command(finished_build(ExitStatus::SUCCESS));
    stage.notices.clear();

    stage.look_from(ON_SCREEN);

    assert_eq!(stage.notices, [NoticeEvent::Read(stage.facts.pane)]);
}

#[test]
fn closing_the_pane_removes_a_command_notice() {
    let mut stage = building_in(IN_ANOTHER_TAB);
    stage.finish_command(finished_build(ExitStatus::SUCCESS));
    stage.notices.clear();

    stage.close_pane();

    assert_eq!(stage.notices, [NoticeEvent::Removed(stage.facts.pane)]);
}
