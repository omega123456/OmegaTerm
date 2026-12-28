use gpui::TestAppContext;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::shells::{ShellDescription, ShellId};

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::waiting_event;
use crate::support::sample_project::{package_command, package_source};
use crate::support::window_tester::WindowTester;

use super::support::{
    ReadProject, deliver, folder_of, names, open_palette, open_project_filter, search_and_choose,
    shells_of_panes,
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
    window.press("tab tab tab");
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

fn use_only_zsh(window: &mut WindowTester<'_>) {
    let zsh = ShellDescription {
        id: ShellId::Zsh,
        program: "/bin/zsh".into(),
    };
    window.receive(Event::ShellsFound(vec![zsh]));
}

#[gpui::test]
fn a_recent_shell_that_is_no_longer_installed_is_not_shown(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    for name in ["New bash tab", "Settings: Mouse", "New zsh tab"] {
        open_palette(&mut window);
        search_and_choose(name, &mut window);
    }
    open_palette(&mut window);
    window.press("shift-tab");
    assert_eq!(
        names(&mut window)[..4],
        [
            "New zsh tab",
            "Settings: Mouse",
            "New bash tab",
            "Split right"
        ]
    );

    use_only_zsh(&mut window);

    assert_eq!(
        names(&mut window)[..3],
        ["New zsh tab", "Settings: Mouse", "Split right"]
    );
    window.type_instead("bash");
    assert!(names(&mut window).is_empty());
}

#[gpui::test]
fn a_recent_new_tab_can_be_chosen_again_without_a_search(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    open_palette(&mut window);
    search_and_choose("New fish tab", &mut window);
    open_palette(&mut window);
    window.press("shift-tab enter");

    assert_eq!(
        shells_of_panes(&window),
        [ShellId::Zsh, ShellId::Fish, ShellId::Fish]
    );
}
