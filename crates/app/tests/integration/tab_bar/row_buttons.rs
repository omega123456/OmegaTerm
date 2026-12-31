use gpui::{Bounds, Pixels, TestAppContext, px};
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::layout::Tab;
use omegaterm_engine::contract::settings::{LookSettings, Settings, TabRows};
use omegaterm_engine::workspace::state::NARROWEST_TAB_BAR;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::agent_event;
use crate::support::window_tester::{Hand, WindowTester};

const SHORTEST_READABLE_NAME: Pixels = px(28.0);

fn window_with_a_hidden_tab_of_two_panes(cx: &mut TestAppContext) -> WindowTester<'_> {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.split_to_the_right();
    window.change(Application::open_default_tab);
    window
}

fn first_tab(window: &WindowTester<'_>) -> Tab {
    window.workspace().layout().tabs[0].clone()
}

#[gpui::test]
fn the_three_dots_of_a_tab_open_its_menu_and_nothing_else(cx: &mut TestAppContext) {
    let mut window = window_with_a_hidden_tab_of_two_panes(cx);
    let shown_tab = window.shown_tab().id;
    let hidden_tab = first_tab(&window).id;

    for tab in [shown_tab, hidden_tab] {
        for hand in Hand::ALL {
            window.click_with(hand, &format!("tab-more-{tab}"));

            assert!(window.is_menu_open("Tab"));
            assert_eq!(window.shown_tab().id, shown_tab);
            window.press("escape");
            assert!(!window.is_menu_open("Tab"));
        }
    }
}

#[gpui::test]
fn the_three_dots_of_a_group_open_its_menu_without_folding_it(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.change(Application::add_group);
    let group = window.workspace().layout().groups[0].clone();

    for hand in Hand::ALL {
        window.click_with(hand, &format!("group-more-{}", group.id));

        assert!(window.is_menu_open("Group"));
        assert_eq!(window.workspace().layout().groups[0], group);
        window.press("escape");
    }
}

#[gpui::test]
fn clicking_a_tab_selects_it_and_toggles_its_pane_list(cx: &mut TestAppContext) {
    let mut window = window_with_a_hidden_tab_of_two_panes(cx);
    let tab = first_tab(&window);
    let row = format!("tab-{}", tab.id);
    let pane = format!("pane-row-{}", tab.focused_pane);

    assert!(window.is_on_screen(&pane));
    window.click(&row);
    assert_eq!(window.shown_tab().id, tab.id);
    assert!(!window.is_on_screen(&pane));

    window.click(&row);
    assert!(window.is_on_screen(&pane));
    window.double_click(&row);
    assert!(window.is_on_screen(&pane));
    assert!(!window.is_on_screen("name-field"));
    assert!(window.has_keyboard_on("Terminal"));
}

#[gpui::test]
fn clicking_the_pane_count_acts_like_clicking_the_tab(cx: &mut TestAppContext) {
    let mut window = window_with_a_hidden_tab_of_two_panes(cx);
    let tab = first_tab(&window);
    let pane = format!("pane-row-{}", tab.focused_pane);

    window.click(&format!("pane-count-{}", tab.id));
    assert_eq!(window.shown_tab().id, tab.id);
    assert!(!window.is_on_screen(&pane));

    window.press("cmd-f6 enter");
    assert!(window.is_on_screen(&pane));
}

struct RowPlaces {
    text: Bounds<Pixels>,
    count: Bounds<Pixels>,
    dots: Bounds<Pixels>,
}

impl RowPlaces {
    fn of(tab: &Tab, window: &mut WindowTester<'_>) -> Self {
        Self {
            text: window.place_of(&format!("tab-name-{}", tab.id)),
            count: window.place_of(&format!("pane-count-{}", tab.id)),
            dots: window.place_of(&format!("tab-more-{}", tab.id)),
        }
    }

    fn assert_side_by_side(&self) {
        assert!(self.text.right() <= self.count.left());
        assert!(self.count.right() <= self.dots.left());
        assert!(self.count.size.width > px(0.0));
    }

    fn assert_same_as(&self, other: &Self) {
        assert_eq!(self.text, other.text);
        assert_eq!(self.count, other.count);
        assert_eq!(self.dots, other.dots);
    }
}

fn setup_with_rows(tab_rows: TabRows) -> SampleSetup {
    let look = LookSettings {
        tab_rows,
        ..LookSettings::default()
    };
    SampleSetup {
        settings: Settings {
            look,
            ..Settings::default()
        },
        ..SampleSetup::default()
    }
}

fn window_with_a_working_agent(setup: SampleSetup, cx: &mut TestAppContext) -> WindowTester<'_> {
    let mut window = WindowTester::open(setup, cx);
    let pane = window.focused_pane();
    window.receive(agent_event(pane, AgentStatus::NeedsYou));
    window.split_to_the_right();
    window
}

fn assert_nothing_moves_when_pointed_at(window: &mut WindowTester<'_>) {
    let tab = first_tab(window);
    window.move_pointer_to(window_corner());
    let before = RowPlaces::of(&tab, window);
    before.assert_side_by_side();

    window.move_pointer_to(before.text.center());

    RowPlaces::of(&tab, window).assert_same_as(&before);
}

fn window_corner() -> gpui::Point<Pixels> {
    gpui::point(px(0.0), px(0.0))
}

#[gpui::test]
fn the_pane_count_and_menu_stay_in_place_on_hover(cx: &mut TestAppContext) {
    for tab_rows in [TabRows::TwoLines, TabRows::OneLine] {
        let mut window = window_with_a_working_agent(setup_with_rows(tab_rows), cx);
        let tab = format!("tab-{}", first_tab(&window).id);

        assert_nothing_moves_when_pointed_at(&mut window);
        window.click(&tab);
        assert_nothing_moves_when_pointed_at(&mut window);
    }
}

#[gpui::test]
fn the_pane_count_stays_beside_the_menu_when_it_has_focus(cx: &mut TestAppContext) {
    let mut window = window_with_a_working_agent(SampleSetup::default(), cx);
    let tab = first_tab(&window);

    window.go_to_with_tab_key_from_tab_bar(&format!("More for {}", tab.name));
    RowPlaces::of(&tab, &mut window).assert_side_by_side();
}

#[gpui::test]
fn a_name_stays_readable_beside_the_pane_count_in_the_narrowest_tab_bar(cx: &mut TestAppContext) {
    let mut window = window_with_a_working_agent(setup_with_rows(TabRows::OneLine), cx);
    let tab = first_tab(&window);
    window.change(|application, cx| {
        application.change_with(
            |workspace| {
                workspace
                    .with_tab_bar_width(NARROWEST_TAB_BAR)
                    .with_renamed_tab(tab.id, "a name that is longer than its room")
            },
            cx,
        );
    });

    RowPlaces::of(&tab, &mut window).assert_side_by_side();
    let name = window.place_of(&format!("tab-name-{}", tab.id));
    assert!(name.size.width >= SHORTEST_READABLE_NAME, "{name:?}");
}

#[gpui::test]
fn the_text_of_a_plain_row_gives_way_to_the_three_dots(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let tab = first_tab(&window);
    let text = format!("tab-{}", tab.id);
    let dots = format!("tab-more-{}", tab.id);

    let pointed_at = window.place_of(&text).center();
    window.move_pointer_to(pointed_at);
    assert!(window.place_of(&text).right() <= window.place_of(&dots).left());

    window.move_pointer_to(window_corner());
    window.go_to_with_tab_key_from_tab_bar(&format!("More for {}", tab.name));
    assert!(window.place_of(&text).right() <= window.place_of(&dots).left());
}

#[gpui::test]
fn the_status_of_a_folded_group_stays_beside_the_three_dots(cx: &mut TestAppContext) {
    let mut window = window_with_a_working_agent(SampleSetup::default(), cx);
    let tab = format!("tab-{}", first_tab(&window).id);
    window.right_click(&tab);
    window.choose_in_menu("Move to a new group");
    let group = window.workspace().layout().groups[0].id;
    let header = format!("group-{group}");
    window.click(&header);
    window.move_pointer_to(window_corner());
    let before = window.place_of(&header);

    window.move_pointer_to(before.center());

    assert_eq!(window.place_of(&header), before);
    let dots = window.place_of(&format!("group-more-{group}"));
    assert!(before.right() <= dots.left());
    assert!(before.top() < dots.top());
    assert!(dots.bottom() < before.bottom());
}
