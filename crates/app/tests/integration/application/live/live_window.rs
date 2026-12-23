use std::path::Path;
use std::rc::Rc;

use gpui::TestAppContext;
use omegaterm_app::alerts::permission::NotificationPermission;
use omegaterm_app::application;
use omegaterm_app::application::starting::open_application;
use omegaterm_engine::contract::activity::PaneActivity;
use omegaterm_engine::engine::EnginePlaces;
use omegaterm_engine::folders::{BundledFolders, PersonalFolders};

use crate::support::sample_application::{SampleApplication, SentRequests};
use crate::support::scripted_system::ScriptedSystem;
use crate::support::window_tester::WindowTester;

pub fn open_window_in<'test>(home: &Path, cx: &'test mut TestAppContext) -> WindowTester<'test> {
    cx.executor().allow_parking();
    cx.update(application::prepare);
    let system = ScriptedSystem::with_permission(NotificationPermission::NotAsked);
    let places = EnginePlaces {
        folders: PersonalFolders::in_home(home),
        bundled: BundledFolders::of_current_program().unwrap(),
        rule_publisher: None,
    };
    let application = cx
        .update(|cx| open_application(places, Rc::new(system.clone()), cx))
        .unwrap();
    let sample = SampleApplication {
        application,
        requests: SentRequests::default(),
        system,
    };
    let window = WindowTester::show(sample, cx);
    window.cx.update(|_, cx| cx.set_reduce_motion(true));
    window
}

pub fn wait_for_the_command_line(window: &mut WindowTester<'_>) {
    window.wait_until("the shell waits for a command", |window| {
        let pane = window.focused_pane();
        window.change(|application, _| {
            application
                .pane(pane)
                .is_some_and(|state| state.activity == PaneActivity::WaitingForCommand)
        })
    });
}

pub fn close(mut window: WindowTester<'_>) {
    window.change(|application, _| application.release_engine());
}
