use gpui::TestAppContext;
use omegaterm_app::application::state::Application;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::waiting_event;
use crate::support::sample_project::{package_command, package_source};
use crate::support::window_tester::WindowTester;

use super::support::{
    ReadProject, deliver, folder_of, names, open_palette, open_project_filter, search_and_choose,
};

fn deliver_commands(window: &mut WindowTester<'_>) {
    let pane = window.focused_pane();
    let folder = folder_of(pane, window);
    window.receive(waiting_event(pane));
    let commands = ["build", "dev", "test"].map(|name| package_command(&folder, name, "vite"));
    deliver(
        ReadProject::with(vec![package_source(&folder, commands.into())]),
        window,
    );
}

#[gpui::test]
fn five_recent_choices_of_both_kinds_come_first(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let chosen = [
        "Bigger text",
        "Smaller text",
        "New group",
        "Shrink the tab bar to icons",
        "Take snapshot",
        "Bigger text",
    ];
    for name in chosen {
        open_palette(&mut window);
        search_and_choose(name, &mut window);
    }
    open_palette(&mut window);
    deliver_commands(&mut window);
    search_and_choose("dev", &mut window);

    open_palette(&mut window);
    deliver_commands(&mut window);

    assert_eq!(
        names(&mut window)[..5],
        [
            "dev",
            "Bigger text",
            "Take snapshot",
            "Shrink the tab bar to icons",
            "New group",
        ]
    );
}

#[gpui::test]
fn each_filter_shows_only_its_own_recent_choices(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    open_palette(&mut window);
    search_and_choose("New group", &mut window);
    open_project_filter(&mut window);
    deliver_commands(&mut window);
    window.press("end enter");

    open_project_filter(&mut window);
    deliver_commands(&mut window);
    assert_eq!(names(&mut window), ["test", "build", "dev", "test"]);
    window.press("tab tab");
    assert_eq!(names(&mut window)[..2], ["New group", "Split right"]);
}

#[gpui::test]
fn going_to_a_pane_is_not_a_recent_choice(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.change(Application::open_default_tab);
    open_palette(&mut window);
    window.press("enter");

    let recent = window.application.read_with(window.cx, |application, _| {
        application.recent_choices().len()
    });
    assert_eq!(recent, 0);
}
