use gpui::TestAppContext;
use omegaterm_app::application::bringing_layouts::WantedLayout;
use omegaterm_app::application::naming_layouts::LayoutSource;
use omegaterm_app::application::state::Application;
use tempfile::TempDir;

use super::live_window::{close, open_window_in};

#[gpui::test]
fn a_saved_layout_and_the_way_back_survive_a_restart(cx: &mut TestAppContext) {
    let home = TempDir::new().unwrap();
    let mut window = open_window_in(home.path(), cx);
    window.change(|application, cx| {
        application.ask_for_layout_name(LayoutSource::OpenTabs, cx);
        application.save_layout_as("Review", cx);
    });
    window.wait_until("the layout is saved", |window| {
        window.change(|application, _| !application.stored_layouts().layouts().is_empty())
    });
    window.change(Application::open_default_tab);
    window.change(|application, cx| {
        let id = application.stored_layouts().layouts()[0].id.clone();
        application.bring_layout_when_agreed(WantedLayout::Saved(id), cx);
    });
    window.wait_until("the way back is kept", |window| {
        window.change(|application, _| application.stored_layouts().snapshots().way_back.is_some())
    });
    close(window);

    let mut window = open_window_in(home.path(), cx);
    window.wait_until("the stored layouts are there", |window| {
        window.change(|application, _| application.stored_layouts().snapshots().way_back.is_some())
    });
    let names = window.change(|application, _| {
        let layouts = application.stored_layouts().layouts();
        let names = layouts.iter().map(|layout| layout.name.clone());
        names.collect::<Vec<_>>()
    });
    assert_eq!(names, ["Review"]);
    assert_eq!(window.workspace().layout().tabs.len(), 1);
    assert!(window.workspace().layout().loaded_from.is_some());

    window.click("show_snapshots");
    window.click("go-back");
    assert_eq!(window.workspace().layout().tabs.len(), 2);
    close(window);
}
