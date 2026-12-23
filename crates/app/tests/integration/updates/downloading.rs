use gpui::TestAppContext;
use omegaterm_app::window::update_stage::{UpdateRequest, UpdateStage};
use omegaterm_engine::contract::agents::Percentage;

use super::signed_package::Signer;
use super::update_tester::{NEW_VERSION, PACKAGE, UpdateTester, available, package_name, ready};

const REFUSED: &str = "Update failed. Your current version still works.";

fn tester_with_offer(cx: &mut TestAppContext) -> UpdateTester<'_> {
    let mut tester = UpdateTester::asking_only(cx);
    tester.publish_new_version();
    tester.ask(UpdateRequest::Check);
    tester.wait_for(&available());
    tester
}

fn half_downloaded() -> UpdateStage {
    UpdateStage::Downloading {
        version: NEW_VERSION.into(),
        percentage: Percentage::limited(50),
    }
}

#[gpui::test]
fn a_finished_download_is_kept_for_the_next_start(cx: &mut TestAppContext) {
    let mut tester = tester_with_offer(cx);

    tester.window.click("Download");

    tester.wait_for(&ready());
    let notice = "0.4.0 installs when you restart.";
    assert!(tester.window.accessible("Status", notice).is_some());
    let saved = tester.saved().take().unwrap().unwrap();
    assert_eq!(saved.version.to_string(), NEW_VERSION);
    assert_eq!(saved.signed.contents, PACKAGE);
}

#[gpui::test]
fn the_progress_is_shown_while_downloading(cx: &mut TestAppContext) {
    let mut tester = tester_with_offer(cx);
    tester.server.hold_back_answers();

    tester.window.click("Download");
    tester.wait_for(&half_downloaded());

    tester.server.let_answers_go();
    tester.wait_for(&ready());
}

#[gpui::test]
fn a_cancelled_download_is_thrown_away_when_it_arrives(cx: &mut TestAppContext) {
    let mut tester = tester_with_offer(cx);
    let answers_before = tester.server.finished_answers();
    tester.server.hold_back_answers();
    tester.window.click("Download");
    tester.wait_for(&half_downloaded());

    tester.window.click("Cancel");
    assert_eq!(tester.stage(), available());

    tester.server.let_answers_go();
    tester.wait_until("the rest arrives", |tester| {
        tester.server.finished_answers() > answers_before
    });
    assert_eq!(tester.stage(), available());
    assert!(!tester.saved().description_file().exists());

    tester.window.click("Download");
    tester.wait_for(&ready());
}

#[gpui::test]
fn later_hides_the_notice_and_keeps_the_download(cx: &mut TestAppContext) {
    let mut tester = tester_with_offer(cx);
    tester.window.click("Download");
    tester.wait_for(&ready());

    tester.window.click("Later");

    let version = NEW_VERSION.into();
    assert_eq!(tester.stage(), UpdateStage::Postponed { version });
    assert!(tester.saved().description_file().exists());

    tester.ask(UpdateRequest::Check);
    assert!(matches!(tester.stage(), UpdateStage::Postponed { .. }));
}

#[gpui::test]
fn a_download_changed_on_the_way_is_refused(cx: &mut TestAppContext) {
    let mut tester = tester_with_offer(cx);
    let mut changed = tester.signer.sign(PACKAGE, &package_name(NEW_VERSION));
    changed.contents.push(b'!');
    tester.server.publish(NEW_VERSION, &changed);

    tester.window.click("Download");

    tester.wait_for(&UpdateStage::Failed);
    assert!(tester.window.accessible("Status", REFUSED).is_some());
    assert!(tester.saved().take().unwrap().is_none());

    tester.publish_new_version();
    tester.window.click("Try again");
    tester.wait_for(&ready());
}

#[gpui::test]
fn a_download_signed_by_someone_else_is_refused(cx: &mut TestAppContext) {
    let mut tester = UpdateTester::asking_only(cx);
    let foreign = Signer::new().sign(PACKAGE, &package_name(NEW_VERSION));
    tester.server.publish(NEW_VERSION, &foreign);

    tester.ask(UpdateRequest::Download);

    tester.wait_for(&UpdateStage::Failed);
    assert!(tester.saved().take().unwrap().is_none());
}

#[gpui::test]
fn an_old_version_offered_as_a_new_one_is_refused(cx: &mut TestAppContext) {
    let mut tester = UpdateTester::asking_only(cx);
    let old = tester.signer.sign(b"old version", &package_name("0.2.0"));
    tester.server.publish(NEW_VERSION, &old);

    tester.ask(UpdateRequest::Download);

    tester.wait_for(&UpdateStage::Failed);
    assert!(tester.saved().take().unwrap().is_none());
}

#[gpui::test]
fn trying_again_without_a_connection_fails_again(cx: &mut TestAppContext) {
    let mut tester = UpdateTester::asking_only(cx);

    tester.ask(UpdateRequest::Download);

    tester.wait_for(&UpdateStage::Failed);
}
