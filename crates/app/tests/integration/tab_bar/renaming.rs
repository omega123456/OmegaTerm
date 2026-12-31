use gpui::{Bounds, Pixels, TestAppContext, point, px};
use omegaterm_app::application::events::{ApplicationEvent, RenamedItem};
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::project_event;
use crate::support::window_tester::WindowTester;

const FIELD: &str = "name-field";
const NEW_NAME: &str = "Shop";
const EDGE_OF_A_ROW: Pixels = px(12.0);

fn window_with_two_tabs_in_a_group(cx: &mut TestAppContext) -> WindowTester<'_> {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.split_to_the_right();
    let tab = format!("tab-{}", window.shown_tab().id);
    window.right_click(&tab);
    window.choose_in_menu("Move to a new group");
    window.change(Application::open_default_tab);
    window
}

fn start_renaming(item: RenamedItem, window: &mut WindowTester<'_>) -> Bounds<Pixels> {
    window.change(|_, cx| cx.emit(ApplicationEvent::RenamingWanted(item)));
    window.cx.simulate_input(NEW_NAME);
    let field = window.place_of(FIELD).center();
    window.move_pointer_to(field);
    window.place_of(FIELD)
}

#[gpui::test]
fn no_button_covers_the_name_field_of_a_tab(cx: &mut TestAppContext) {
    let mut window = window_with_two_tabs_in_a_group(cx);
    let tab = window.workspace().layout().tabs[0].id;
    let row_end = window.place_of(&format!("tab-more-{tab}")).right();

    let field = start_renaming(RenamedItem::Tab(tab), &mut window);

    assert!(!window.is_on_screen(&format!("tab-more-{tab}")));
    assert!(!window.is_on_screen(&format!("pane-count-{tab}")));
    assert!(field.right() >= row_end - EDGE_OF_A_ROW, "{field:?}");
}

#[gpui::test]
fn no_button_covers_the_name_field_of_a_group(cx: &mut TestAppContext) {
    let mut window = window_with_two_tabs_in_a_group(cx);
    let group = window.workspace().layout().groups[0].id;
    let row_end = window.place_of(&format!("group-more-{group}")).right();

    let field = start_renaming(RenamedItem::Group(group), &mut window);

    assert!(!window.is_on_screen(&format!("group-more-{group}")));
    assert!(field.right() >= row_end - EDGE_OF_A_ROW, "{field:?}");
}

#[gpui::test]
fn the_mouse_only_edits_the_name_in_the_field(cx: &mut TestAppContext) {
    let mut window = window_with_two_tabs_in_a_group(cx);
    let shown_tab = window.shown_tab().id;
    let group = window.workspace().layout().groups[0].clone();
    let tab = window.workspace().layout().tabs[0].id;

    for item in [RenamedItem::Tab(tab), RenamedItem::Group(group.id)] {
        let field = start_renaming(item, &mut window);
        window.click(FIELD);
        window.double_click(FIELD);
        window.drag(FIELD, point(field.left() + px(1.0), field.center().y));

        assert!(window.is_on_screen(FIELD));
        assert_eq!(window.shown_tab().id, shown_tab);
        assert_eq!(
            window.workspace().layout().groups[0].is_folded,
            group.is_folded
        );
        assert_eq!(window.workspace().layout().tabs[0].id, tab);
        window.press("escape");
    }
}

#[gpui::test]
fn dragging_in_the_field_selects_what_the_next_letter_replaces(cx: &mut TestAppContext) {
    let mut window = window_with_two_tabs_in_a_group(cx);
    let group = window.workspace().layout().groups[0].id;
    let field = start_renaming(RenamedItem::Group(group), &mut window);
    let after_the_text = point(field.right() - px(12.0), field.center().y);
    let before_the_text = point(field.left() + px(6.0), field.center().y);

    window.press_and_drag(after_the_text, before_the_text);
    window.let_go_at(before_the_text);
    window.cx.simulate_input("x");
    window.press("enter");

    assert_eq!(window.workspace().layout().groups[0].name, "x");
}

#[gpui::test]
fn leaving_the_field_without_typing_keeps_the_automatic_name(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    window.receive(project_event(pane, "omegaTerm"));

    window.press_shortcut(ShortcutAction::RenameTab);
    window.press("enter");
    window.receive(project_event(pane, "AxoPane"));

    assert_eq!(window.tab_names(), ["AxoPane"]);
}

#[gpui::test]
fn a_typed_name_stays_even_when_it_is_the_automatic_one(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    window.receive(project_event(pane, "omegaTerm"));

    window.press_shortcut(ShortcutAction::RenameTab);
    window.cx.simulate_input("omegaTerm");
    window.press("enter");
    window.receive(project_event(pane, "AxoPane"));

    assert_eq!(window.tab_names(), ["omegaTerm"]);
}

#[gpui::test]
fn clearing_the_field_brings_the_automatic_name_back(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    window.receive(project_event(pane, "omegaTerm"));
    window.press_shortcut(ShortcutAction::RenameTab);
    window.cx.simulate_input(NEW_NAME);
    window.press("enter");
    assert_eq!(window.tab_names(), [NEW_NAME]);

    window.press_shortcut(ShortcutAction::RenameTab);
    window.press("backspace enter");

    assert_eq!(window.tab_names(), ["omegaTerm"]);
}
