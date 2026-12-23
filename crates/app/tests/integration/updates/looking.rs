use std::time::Duration;

use gpui::TestAppContext;
use omegaterm_app::window::update_stage::{UpdateRequest, UpdateStage};
use omegaterm_engine::contract::settings::UpdateChecks;

use super::signed_package::Signer;
use super::update_tester::{UpdateTester, available, package_name};

const SHORTLY_AFTER_START: Duration = Duration::from_secs(5);
const AN_HOUR: Duration = Duration::from_hours(1);
const A_DAY: Duration = Duration::from_hours(24);

#[gpui::test]
fn a_new_version_is_offered_when_asked(cx: &mut TestAppContext) {
    let mut tester = UpdateTester::asking_only(cx);
    tester.publish_new_version();

    tester.ask(UpdateRequest::Check);

    tester.wait_for(&available());
    let notice = "Version 0.4.0 is available.";
    assert!(tester.window.accessible("Status", notice).is_some());
}

#[gpui::test]
fn checking_is_shown_until_the_answer_arrives(cx: &mut TestAppContext) {
    let mut tester = UpdateTester::asking_only(cx);
    let old = Signer::new().sign(b"same version", &package_name("0.3.0"));
    tester.server.publish("0.3.0", &old);
    assert_eq!(tester.stage(), UpdateStage::Nothing);
    tester.server.hold_back_answers();

    tester.ask(UpdateRequest::Check);
    assert_eq!(tester.stage(), UpdateStage::Checking);

    tester.server.let_answers_go();
    tester.wait_for(&UpdateStage::UpToDate);
}

#[gpui::test]
fn older_versions_are_never_offered(cx: &mut TestAppContext) {
    let mut tester = UpdateTester::asking_only(cx);
    let old = tester.signer.sign(b"old version", &package_name("0.2.9"));
    tester.server.publish("0.2.9", &old);

    tester.ask(UpdateRequest::Check);

    tester.wait_for(&UpdateStage::UpToDate);
}

#[gpui::test]
fn a_check_without_an_answer_says_so(cx: &mut TestAppContext) {
    let mut tester = UpdateTester::asking_only(cx);

    tester.ask(UpdateRequest::Check);

    tester.wait_for(&UpdateStage::NotReached);
}

#[gpui::test]
fn the_first_check_comes_shortly_after_the_start(cx: &mut TestAppContext) {
    let mut tester = UpdateTester::with_checks(UpdateChecks::Daily, cx);
    tester.publish_new_version();
    assert_eq!(tester.server.feed_requests(), 0);

    tester.window.let_time_pass(SHORTLY_AFTER_START);

    tester.wait_for(&available());
    assert_eq!(tester.server.feed_requests(), 1);
}

#[gpui::test]
fn no_check_happens_when_checks_are_off(cx: &mut TestAppContext) {
    let mut tester = UpdateTester::asking_only(cx);
    tester.publish_new_version();

    tester.window.let_time_pass(A_DAY);
    assert_eq!(tester.server.feed_requests(), 0);

    tester.choose_checks(UpdateChecks::Hourly);
    tester.window.let_time_pass(SHORTLY_AFTER_START);
    tester.wait_for(&available());
}

#[gpui::test]
fn a_failed_check_by_itself_stays_quiet_and_is_repeated(cx: &mut TestAppContext) {
    let mut tester = UpdateTester::with_checks(UpdateChecks::Daily, cx);
    tester.window.let_time_pass(SHORTLY_AFTER_START);
    tester.wait_until("the first check ends", |tester| {
        tester.server.finished_answers() == 1
    });
    assert_eq!(tester.stage(), UpdateStage::Nothing);

    tester.publish_new_version();
    tester.wait_until("the check is repeated", |tester| {
        tester.window.let_time_pass(AN_HOUR);
        tester.stage() == available()
    });
}
