use gpui::TestAppContext;
use omegaterm_app::application::bringing_layouts::WantedLayout;
use omegaterm_app::application::state::Application;
use omegaterm_app::application::stored_layouts::LayoutUse;
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::settings::{GeneralSettings, Settings};
use omegaterm_engine::contract::stored_layouts::{LayoutsRequest, Replacement};

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{agent_event, running_event};
use crate::support::window_tester::WindowTester;

use super::support::{
    has_sent_layouts, id, last_saved, last_way_back, layout_with_tabs, open_row, saved,
    window_with_layouts, with_folder,
};

fn window_with_review(cx: &mut TestAppContext) -> WindowTester<'_> {
    let review = saved("review", layout_with_tabs(&["server", "client"]));
    window_with_layouts(vec![review], cx)
}

fn use_of_review(window: &mut WindowTester<'_>) -> LayoutUse {
    window.change(|application, _| {
        let layout = application.stored_layouts().layout(&id("review")).unwrap();
        application.use_of_layout(layout)
    })
}

fn load_review(window: &mut WindowTester<'_>) {
    window.click("show_layouts");
    open_row(window, "review");
    window.click("load-layout");
}

#[gpui::test]
fn loading_replaces_the_tabs_at_once_when_nothing_runs(cx: &mut TestAppContext) {
    let mut window = window_with_review(cx);
    let earlier = window.workspace().layout().clone();

    load_review(&mut window);

    assert_eq!(window.tab_names(), ["server", "client"]);
    assert!(!window.is_on_screen("layouts-list"));
    assert!(window.has_keyboard_on("Terminal"));
    assert!(window.accessible("Status", "review loaded").is_some());
    assert_eq!(use_of_review(&mut window), LayoutUse::InUse);
    assert!(has_sent_layouts(
        &window,
        &LayoutsRequest::MarkUsed(id("review"))
    ));
    let way_back = last_way_back(&window).unwrap();
    assert_eq!(way_back.replacement, Replacement::Loaded("review".into()));
    assert_eq!(way_back.layout, earlier);
}

#[gpui::test]
fn loading_asks_before_it_stops_an_agent(cx: &mut TestAppContext) {
    let mut window = window_with_review(cx);
    let pane = window.focused_pane();
    window.receive(agent_event(pane, AgentStatus::Working));

    load_review(&mut window);
    let question = "Load \"review\" and stop 1 agent?";
    assert!(window.accessible("AlertDialog", question).is_some());
    window.press("escape");
    assert_eq!(window.focused_pane(), pane);
    assert!(window.is_on_screen("layouts-list"));

    window.click("load-layout");
    window.click("Load and stop");
    assert_eq!(window.tab_names(), ["server", "client"]);
}

#[gpui::test]
fn the_question_offers_to_add_the_tabs_instead(cx: &mut TestAppContext) {
    let mut window = window_with_review(cx);
    let pane = window.focused_pane();
    window.receive(agent_event(pane, AgentStatus::Working));

    load_review(&mut window);
    window.click("Add tabs");

    assert_eq!(window.workspace().layout().tabs.len(), 3);
    assert!(window.workspace().all_panes().contains(&pane));
}

#[gpui::test]
fn a_running_command_stops_unasked_only_when_the_setting_says_so(cx: &mut TestAppContext) {
    let setup = SampleSetup {
        settings: Settings {
            general: GeneralSettings {
                ask_before_stopping: false,
                ..GeneralSettings::default()
            },
            ..Settings::default()
        },
        ..SampleSetup::default()
    };
    let mut window = WindowTester::open(setup, cx);
    window.receive(Event::LayoutsChanged(vec![saved(
        "review",
        layout_with_tabs(&["server"]),
    )]));
    let pane = window.focused_pane();
    window.receive(running_event(pane, "cargo build"));

    load_review(&mut window);

    assert_eq!(window.tab_names(), ["server"]);
}

#[gpui::test]
fn undo_brings_the_earlier_layout_back(cx: &mut TestAppContext) {
    let mut window = window_with_review(cx);
    let before = window.tab_names();
    load_review(&mut window);

    window.click("undo-layout-change");

    assert_eq!(window.tab_names(), before);
    assert_eq!(use_of_review(&mut window), LayoutUse::NotInUse);
    assert!(window.accessible("Status", "Your layout is back").is_some());
}

#[gpui::test]
fn a_changed_layout_can_be_saved_and_the_saving_undone(cx: &mut TestAppContext) {
    let mut window = window_with_review(cx);
    load_review(&mut window);
    let original =
        window.change(|application, _| application.stored_layouts().layouts()[0].clone());
    window.change(Application::open_default_tab);
    assert_eq!(use_of_review(&mut window), LayoutUse::InUseAndChanged);

    window.click("show_layouts");
    let label = "review, 2 tabs, 2 panes · In use, changed";
    assert!(window.accessible("Button", label).is_some());
    open_row(&mut window, "review");
    window.click("save-layout-changes");
    assert_eq!(last_saved(&window).unwrap().layout.tabs.len(), 3);

    window.click("undo-layout-change");
    assert_eq!(last_saved(&window).unwrap().layout, original.layout);
}

#[gpui::test]
fn reloading_brings_the_saved_version_back(cx: &mut TestAppContext) {
    let mut window = window_with_review(cx);
    load_review(&mut window);
    window.change(Application::open_default_tab);

    window.click("show_layouts");
    open_row(&mut window, "review");
    window.click("reload-layout");

    assert_eq!(window.tab_names(), ["server", "client"]);
    let way_back = last_way_back(&window).unwrap();
    assert_eq!(way_back.replacement, Replacement::Reloaded("review".into()));
}

#[gpui::test]
fn a_layout_in_use_offers_neither_loading_nor_saving_while_it_is_the_same(cx: &mut TestAppContext) {
    let mut window = window_with_review(cx);
    load_review(&mut window);

    window.click("show_layouts");
    open_row(&mut window, "review");

    for button in ["load-layout", "reload-layout", "save-layout-changes"] {
        assert!(!window.is_on_screen(button), "{button}");
    }
    assert!(window.is_on_screen("rename-layout"));
}

#[gpui::test]
fn another_folder_does_not_mark_the_layout_as_changed_but_can_be_saved(cx: &mut TestAppContext) {
    let elsewhere = with_folder(layout_with_tabs(&["server"]), "/");
    let mut window = window_with_layouts(vec![saved("review", elsewhere)], cx);
    load_review(&mut window);
    let pane = window.focused_pane();
    window.receive(Event::Pane {
        pane,
        event: omegaterm_engine::contract::events::PaneEvent::FolderChanged("/somewhere".into()),
    });

    assert_eq!(use_of_review(&mut window), LayoutUse::InUse);
    window.click("show_layouts");
    open_row(&mut window, "review");
    assert!(window.is_on_screen("save-layout-changes"));
}

#[gpui::test]
fn a_layout_that_is_gone_changes_nothing(cx: &mut TestAppContext) {
    let mut window = window_with_layouts(Vec::new(), cx);
    let before = window.workspace();

    window.change(|application, cx| {
        for wanted in [
            WantedLayout::Saved(id("gone")),
            WantedLayout::Snapshot(id("gone")),
        ] {
            application.bring_layout_when_agreed(wanted, cx);
        }
        application.add_tabs_of_layout(&id("gone"), cx);
        application.save_changes_to_layout(&id("gone"), cx);
        application.delete_layout_when_agreed(&id("gone"), cx);
        application.undo_layout_change(cx);
    });

    assert_eq!(window.workspace(), before);
}

#[gpui::test]
fn loading_and_adding_say_when_a_folder_is_gone(cx: &mut TestAppContext) {
    let layout = with_folder(layout_with_tabs(&["server"]), "/a/folder/that/is/gone");
    let text = "The folder /a/folder/that/is/gone is gone. The pane opened in ~.";
    let mut window = window_with_layouts(vec![saved("review", layout)], cx);

    for button in ["add-layout-tabs", "load-layout"] {
        assert!(!window.is_on_screen("notice-strip"), "{button}");
        window.click("show_layouts");
        open_row(&mut window, "review");
        window.click(button);
        assert!(window.accessible("Status", text).is_some(), "{button}");
        window.click("OK");
    }
}
