use std::sync::Arc;

use gpui::{Modifiers, TestAppContext, px, size};
use omegaterm_app::application::state::Application;
use omegaterm_app::window::update_stage::UpdateStage;
use omegaterm_engine::contract::agents::{AgentStatus, Percentage};
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::notices::NoticeKind;
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::settings::Settings;

use crate::support::clickable::{
    Clickable, assert_all_show_that_they_can_be_clicked, assert_does_not_react,
};
use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{agent_event, notice_event};
use crate::support::window_tester::WindowTester;

const HIGH_ENOUGH_FOR_A_WHOLE_PAGE: f32 = 2600.0;
const WIDTH: f32 = 1200.0;
const EXPECTED_IN_THE_WINDOW: [&str; 9] = [
    "sidebar",
    "new-terminal",
    "waiting-agents",
    "group",
    "tab",
    "tab-more",
    "pane-row",
    "zoom",
    "divider",
];

fn window_without_motion(cx: &mut TestAppContext) -> WindowTester<'_> {
    let window = WindowTester::open(SampleSetup::default(), cx);
    window.cx.update(|_, cx| cx.set_reduce_motion(true));
    window
}

fn high_window(cx: &mut TestAppContext) -> WindowTester<'_> {
    let window = window_without_motion(cx);
    window
        .cx
        .simulate_resize(size(px(WIDTH), px(HIGH_ENOUGH_FOR_A_WHOLE_PAGE)));
    window
}

fn window_with_everything(cx: &mut TestAppContext) -> WindowTester<'_> {
    let mut window = window_without_motion(cx);
    window.change(Application::add_group);
    window.split_to_the_right();
    let tab = window.shown_tab().id;
    window.change(|application, cx| {
        application.change_with(|workspace| workspace.with_panes_listed(tab, true), cx);
    });
    let waiting_pane = window.focused_pane();
    window.receive(agent_event(waiting_pane, AgentStatus::NeedsYou));
    window
}

fn window_with_hidden_pane(cx: &mut TestAppContext) -> WindowTester<'_> {
    let mut window = window_without_motion(cx);
    let hidden_pane = window.focused_pane();
    window.change(Application::open_default_tab);
    window.receive(notice_event(hidden_pane, NoticeKind::NeedsYou));
    window
}

fn assert_page_reacts(page: SettingsPage, cx: &mut TestAppContext) {
    let window = high_window(cx);
    let application = window.application.clone();
    let added = Clickable::added_by(window.cx, |cx| {
        application.update(cx, |application, cx| application.open_settings(page, cx));
    });

    assert_all_show_that_they_can_be_clicked(&added, window.cx);
}

#[gpui::test]
fn everything_clickable_in_the_window_shows_it(cx: &mut TestAppContext) {
    let window = window_with_everything(cx);

    let clickables = Clickable::all_in_window(window.cx);

    for expected in EXPECTED_IN_THE_WINDOW {
        let is_there = clickables
            .iter()
            .any(|clickable| clickable.selector().starts_with(expected));
        assert!(is_there, "there is no {expected}");
    }
    assert_all_show_that_they_can_be_clicked(&clickables, window.cx);
}

#[gpui::test]
fn everything_clickable_in_the_icon_only_tab_bar_shows_it(cx: &mut TestAppContext) {
    let mut window = window_with_everything(cx);
    window.change(Application::switch_tab_bar);

    let clickables = Clickable::all_in_window(window.cx);

    assert_all_show_that_they_can_be_clicked(&clickables, window.cx);
}

#[gpui::test]
fn the_buttons_of_every_notice_in_the_strip_show_that_they_can_be_clicked(cx: &mut TestAppContext) {
    let mut window = window_without_motion(cx);
    let version = || "0.4.0".to_owned();
    let stages = [
        UpdateStage::Available { version: version() },
        UpdateStage::Downloading {
            version: version(),
            percentage: Percentage::limited(40),
        },
        UpdateStage::Ready { version: version() },
        UpdateStage::Failed,
    ];
    for stage in stages {
        window.change(|application, cx| application.show_update(UpdateStage::Nothing, cx));
        let application = window.application.clone();
        let added = Clickable::added_by(window.cx, |cx| {
            application.update(cx, |application, cx| application.show_update(stage, cx));
        });
        assert_all_show_that_they_can_be_clicked(&added, window.cx);
    }

    window.change(|application, cx| application.ask_about_notifications(true, cx));
    let clickables = Clickable::all_in_window(window.cx);
    assert!(
        clickables
            .iter()
            .any(|button| button.selector() == "Turn on")
    );
    assert_all_show_that_they_can_be_clicked(&clickables, window.cx);
}

#[gpui::test]
fn the_reopen_button_shows_that_it_can_be_clicked(cx: &mut TestAppContext) {
    let mut window = window_without_motion(cx);
    window.change(Application::open_default_tab);
    let added = Clickable::added_by(window.cx, |cx| cx.simulate_keystrokes("cmd-w"));

    assert!(added.iter().any(|button| button.selector() == "reopen"));
    assert_all_show_that_they_can_be_clicked(&added, window.cx);
}

#[gpui::test]
fn popups_and_the_bell_list_show_that_they_can_be_clicked(cx: &mut TestAppContext) {
    let window = window_with_hidden_pane(cx);
    let clickables = Clickable::all_in_window(window.cx);
    let has_popup = clickables
        .iter()
        .any(|clickable| clickable.selector().starts_with("popup-"));
    assert!(has_popup);
    assert_all_show_that_they_can_be_clicked(&clickables, window.cx);

    let application = window.application.clone();
    let added = Clickable::added_by(window.cx, |cx| {
        application.update(cx, Application::switch_notice_list);
    });

    assert!(
        added
            .iter()
            .any(|row| row.selector().starts_with("notice-"))
    );
    assert_all_show_that_they_can_be_clicked(&added, window.cx);
}

#[gpui::test]
fn the_buttons_of_a_question_show_that_they_can_be_clicked(cx: &mut TestAppContext) {
    let window = window_with_everything(cx);
    let application = window.application.clone();

    let added = Clickable::added_by(window.cx, |cx| {
        application.update(cx, Application::quit_when_agreed);
    });

    assert!(
        added
            .iter()
            .any(|button| button.selector() == "Quit and stop")
    );
    assert_all_show_that_they_can_be_clicked(&added, window.cx);
}

#[gpui::test]
fn the_items_of_every_menu_show_that_they_can_be_clicked(cx: &mut TestAppContext) {
    let mut window = window_with_everything(cx);
    let tab = window.shown_tab();
    let group = window.workspace().layout().groups[0].id;
    let openers = [
        "new-tab-menu".to_owned(),
        format!("tab-more-{}", tab.id),
        format!("group-more-{group}"),
        format!("pane-more-{}", tab.focused_pane),
    ];
    for opener in openers {
        let place = window.place_of(&opener).center();
        let added = Clickable::added_by(window.cx, |cx| {
            cx.simulate_click(place, Modifiers::default());
        });
        assert_all_show_that_they_can_be_clicked(&added, window.cx);
        window.press("escape");
    }
}

#[gpui::test]
fn everything_clickable_on_the_general_page_shows_it(cx: &mut TestAppContext) {
    assert_page_reacts(SettingsPage::General, cx);
}

#[gpui::test]
fn everything_clickable_on_the_look_page_shows_it(cx: &mut TestAppContext) {
    assert_page_reacts(SettingsPage::Look, cx);
}

#[gpui::test]
fn everything_clickable_on_the_keys_page_shows_it(cx: &mut TestAppContext) {
    assert_page_reacts(SettingsPage::Keys, cx);
}

#[gpui::test]
fn everything_clickable_on_the_mouse_page_shows_it(cx: &mut TestAppContext) {
    assert_page_reacts(SettingsPage::Mouse, cx);
}

#[gpui::test]
fn everything_clickable_on_the_alerts_page_shows_it(cx: &mut TestAppContext) {
    assert_page_reacts(SettingsPage::Alerts, cx);
}

#[gpui::test]
fn the_choices_of_a_dropdown_show_that_they_can_be_clicked(cx: &mut TestAppContext) {
    let mut window = high_window(cx);
    window.change(|application, cx| application.open_settings(SettingsPage::General, cx));
    let field = window.place_of("Check for updates").center();

    let added = Clickable::added_by(window.cx, |cx| {
        cx.simulate_click(field, Modifiers::default());
    });

    assert_all_show_that_they_can_be_clicked(&added, window.cx);
}

#[gpui::test]
fn the_resets_of_changed_settings_show_that_they_can_be_clicked(cx: &mut TestAppContext) {
    let mut window = high_window(cx);
    let mut settings = Settings::default();
    settings.look.font_size = 20.0;
    settings.look.ligatures = !settings.look.ligatures;
    window.receive(Event::SettingsChanged(Arc::new(settings)));
    window.change(|application, cx| application.open_settings(SettingsPage::Look, cx));
    let reset_page = window.place_of("reset-page").center();

    let added = Clickable::added_by(window.cx, |cx| {
        cx.simulate_click(reset_page, Modifiers::default());
    });

    assert_eq!(added.len(), 2);
    assert_all_show_that_they_can_be_clicked(&added, window.cx);
    let resets: Vec<Clickable> = Clickable::all_in_window(window.cx)
        .into_iter()
        .filter(|clickable| clickable.selector().starts_with("reset-"))
        .collect();
    assert!(resets.len() >= 2, "{resets:?}");
    assert_all_show_that_they_can_be_clicked(&resets, window.cx);
}

#[gpui::test]
fn the_colour_picker_shows_what_can_be_clicked(cx: &mut TestAppContext) {
    let mut window = high_window(cx);
    window.change(|application, cx| application.open_settings(SettingsPage::Look, cx));
    let swatch = window.place_of("choose-fish_color_command").center();
    let picker = Clickable::added_by(window.cx, |cx| {
        cx.simulate_click(swatch, Modifiers::default());
    });
    let one_swatch_and_the_choices: Vec<Clickable> = picker
        .iter()
        .filter(|clickable| !clickable.selector().starts_with("swatch-"))
        .chain(
            picker
                .iter()
                .find(|clickable| clickable.selector().starts_with("swatch-")),
        )
        .cloned()
        .collect();
    assert_all_show_that_they_can_be_clicked(&one_swatch_and_the_choices, window.cx);

    let sliders = window.place_of("Choose with: Sliders").center();
    let added = Clickable::added_by(window.cx, |cx| {
        cx.simulate_click(sliders, Modifiers::default());
    });

    assert_eq!(added.len(), 3);
    assert_all_show_that_they_can_be_clicked(&added, window.cx);
}

#[gpui::test]
fn what_is_switched_off_or_only_text_does_not_react(cx: &mut TestAppContext) {
    let mut window = high_window(cx);
    window.change(|application, cx| {
        application.open_settings(SettingsPage::Look, cx);
        application.show_update(
            UpdateStage::Available {
                version: "0.4.0".into(),
            },
            cx,
        );
    });

    for selector in ["undo-settings", "blur", "strip-text"] {
        assert_does_not_react(selector, window.cx);
    }

    window.change(|application, cx| application.show_note("Copied", cx));
    assert_does_not_react("feedback", window.cx);
}
