use std::time::Duration;

use gpui::TestAppContext;
use omegaterm_app::window::update_stage::UpdateStage;
use omegaterm_engine::contract::activity::{ExitStatus, FinishedCommand};
use omegaterm_engine::contract::agents::{AgentStatus, Percentage};
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::notices::NoticeKind;
use omegaterm_engine::contract::remote::{LoginNotice, ServerName};

use crate::support::events_elsewhere::login_notice_event;
use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{agent_event, notice_event};
use crate::support::window_tester::WindowTester;

fn finished_event(pane: PaneId, code: i32) -> Event {
    ending_event(
        pane,
        FinishedCommand {
            text: Some("cargo build".into()),
            exit_status: ExitStatus(code),
            is_exit_status_known: true,
            duration: Duration::from_secs(4),
        },
    )
}

fn ending_event(pane: PaneId, finished: FinishedCommand) -> Event {
    Event::Pane {
        pane,
        event: PaneEvent::CommandFinished(finished),
    }
}

fn spoken(window: &mut WindowTester<'_>) -> String {
    window.change(|application, _| application.spoken().text.to_string())
}

fn times_spoken(window: &mut WindowTester<'_>) -> u64 {
    window.change(|application, _| application.spoken().number)
}

#[gpui::test]
fn finished_commands_are_announced_with_their_result(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();

    window.receive(finished_event(pane, 0));
    assert_eq!(spoken(&mut window), "cargo build finished");
    let announced = window.accessible("Status", "cargo build finished");
    assert!(announced.is_some());

    window.receive(finished_event(pane, 101));
    assert_eq!(spoken(&mut window), "cargo build failed with exit code 101");
}

#[gpui::test]
fn a_command_with_an_unknown_result_is_announced_without_claiming_one(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    let finished = FinishedCommand {
        text: Some("cargo build".into()),
        exit_status: ExitStatus::SUCCESS,
        is_exit_status_known: false,
        duration: Duration::from_secs(4),
    };

    window.receive(ending_event(pane, finished));

    assert_eq!(spoken(&mut window), "cargo build ended");
}

#[gpui::test]
fn a_notice_is_announced(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    window.change(|application, cx| application.open_default_tab(cx));

    window.receive(notice_event(pane, NoticeKind::MayBeWaiting));

    assert_eq!(spoken(&mut window), "Claude Code may be waiting for you");
}

#[gpui::test]
fn a_failed_agent_is_announced_once(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    window.receive(agent_event(pane, AgentStatus::Working));
    window.change(|application, cx| application.open_default_tab(cx));

    window.receive(finished_event(pane, 1));
    window.receive(notice_event(pane, NoticeKind::Failed));

    assert_eq!(times_spoken(&mut window), 1);
    assert_eq!(spoken(&mut window), "Claude Code has stopped with an error");
}

#[gpui::test]
fn each_state_of_an_update_is_announced_once(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    for downloaded in [10, 20, 30] {
        let stage = UpdateStage::Downloading {
            version: "0.4.0".into(),
            percentage: Percentage::limited(downloaded),
        };
        window.change(|application, cx| application.show_update(stage, cx));
    }

    assert_eq!(times_spoken(&mut window), 1);
    assert_eq!(spoken(&mut window), "Downloading 0.4.0");
}

#[gpui::test]
fn each_label_of_a_login_is_announced_once(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    let server = ServerName::new("web1");
    let connecting = LoginNotice::Connecting(server.clone());
    window.receive(login_notice_event(pane, Some(connecting)));
    assert_eq!(spoken(&mut window), "Connecting to web1");

    let failed = LoginNotice::Failed(server.clone());
    window.receive(login_notice_event(pane, Some(failed)));
    window.receive(finished_event(pane, 255));
    assert_eq!(spoken(&mut window), "Login failed");
    window.receive(login_notice_event(pane, None));
    assert_eq!(times_spoken(&mut window), 2);

    window.receive(login_notice_event(pane, Some(LoginNotice::Lost(server))));
    assert_eq!(spoken(&mut window), "Connection lost");
    assert_eq!(times_spoken(&mut window), 3);
}

#[gpui::test]
fn another_result_after_a_failed_login_is_still_announced(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    let failed = LoginNotice::Failed(ServerName::new("web1"));
    window.receive(login_notice_event(pane, Some(failed)));

    window.receive(finished_event(pane, 1));

    assert_eq!(spoken(&mut window), "cargo build failed with exit code 1");
}
