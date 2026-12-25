use gpui::TestAppContext;
use omegaterm_app::application::events::ApplicationEvent;
use omegaterm_app::application::state::Application;
use omegaterm_app::window::update_stage::{UpdateRequest, UpdateStage};
use omegaterm_engine::contract::agents::Percentage;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::problems::SettingsProblem;
use omegaterm_engine::contract::remembered_state::RememberRequest;
use omegaterm_engine::contract::requests::Request;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::home;
use crate::support::window_tester::WindowTester;

const PROBLEM: &str = "settings.toml, line 3: There is no setting called \"fontsize\". And 1 more.";
const QUESTION: &str = "Get a notice when an agent needs you, or when an agent or a long command \
     finishes, while omegaTerm is in the background.";
const UPDATE: &str = "Version 0.4.0 is available.";

fn version() -> String {
    "0.4.0".into()
}

fn problem() -> SettingsProblem {
    SettingsProblem {
        line: Some(3),
        message: "There is no setting called \"fontsize\".".into(),
    }
}

#[gpui::test]
fn one_notice_shows_at_a_time_in_order_of_importance(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.change(|application, cx| {
        application.show_update(UpdateStage::Available { version: version() }, cx);
        application.ask_about_notifications(true, cx);
        application.receive(
            Event::SettingsProblemsChanged(vec![problem(), problem()]),
            cx,
        );
    });

    assert!(window.accessible("Status", PROBLEM).is_some());
    assert!(window.accessible("Status", QUESTION).is_none());

    window.receive(Event::SettingsProblemsChanged(Vec::new()));
    assert!(window.accessible("Status", QUESTION).is_some());

    window.click("Not now");
    assert!(window.accessible("Status", UPDATE).is_some());
    let declined = Request::Remember(RememberRequest::NotificationsDeclined);
    assert!(window.has_sent(|request| *request == declined));

    window.click("Download");
    let wanted = ApplicationEvent::UpdateWanted(UpdateRequest::Download);
    assert!(window.events().contains(&wanted));
}

#[gpui::test]
fn a_settings_problem_opens_the_file(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.receive(Event::SettingsProblemsChanged(vec![problem()]));

    window.click("Open the file");

    let settings_file = home().join(".omegaterm/settings.toml");
    assert_eq!(window.system.edited_files(), [settings_file]);
}

#[gpui::test]
fn a_download_shows_its_progress(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let stage = UpdateStage::Downloading {
        version: version(),
        percentage: Percentage::limited(40),
    };
    window.change(|application, cx| application.show_update(stage, cx));

    let progress = window.accessible("ProgressIndicator", "Downloading 0.4.0");

    assert_eq!(progress.unwrap().state("numeric_value"), 40.0);
}

#[gpui::test]
fn the_icon_only_tab_bar_shows_only_the_icon_of_a_notice(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.change(|application, cx| {
        application.show_update(UpdateStage::Available { version: version() }, cx);
        application.switch_tab_bar(cx);
    });

    assert!(!window.is_on_screen("notice-strip"));
    assert!(window.accessible("Button", UPDATE).is_some());

    window.change(Application::switch_tab_bar);
    assert!(window.is_on_screen("notice-strip"));
}
