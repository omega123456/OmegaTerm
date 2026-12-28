use std::sync::Arc;

use gpui::{CursorStyle, Pixels, Point, TestAppContext, point, px, size};
use omegaterm_app::application::open_list::OpenList;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::notices::NoticeKind;
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::workspace::panes::Divider;

use crate::application::worktrees::support::{main_checkout, open_dialog, repository_event};
use crate::support::pointer_style::shown_pointer_style;
use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{agent_event, notice_event};
use crate::support::window_tester::WindowTester;
use crate::terminal_pane::completion_samples::{settings_without_pane_padding, with_completions};

const DRAGGED_BY: Pixels = px(-200.0);
const INSIDE_THE_MARGIN: Pixels = px(4.0);
const NARROW_WIDTH: Pixels = px(620.0);
const WINDOW_HEIGHT: Pixels = px(760.0);

fn split_window(cx: &mut TestAppContext) -> WindowTester<'_> {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.cx.update(|_, cx| cx.set_reduce_motion(true));
    window.split_to_the_right();
    window
}

fn put_divider_under(window: &mut WindowTester<'_>, popup: &str) -> Point<Pixels> {
    let panes = window.place_of("panes");
    let middle = window.place_of(popup).center();
    let divider = Divider {
        tab: window.shown_tab().id,
        path: Vec::new(),
    };
    let share = f64::from((middle.x - panes.left()) / panes.size.width);
    window.change(|application, cx| {
        application.change_with(|workspace| workspace.with_divider_at(&divider, share), cx);
    });
    let covered = point(window.place_of("divider").center().x, middle.y);
    assert!(window.place_of(popup).contains(&covered), "{popup}");
    covered
}

fn reacts_to_pointer_at(window: &mut WindowTester<'_>, position: Point<Pixels>) -> bool {
    window.move_pointer_to(position);
    shown_pointer_style(window.cx) == CursorStyle::ResizeColumn
}

fn moves_when_dragged_from(window: &mut WindowTester<'_>, start: Point<Pixels>) -> bool {
    let place_before = window.place_of("divider");
    let target = start + point(DRAGGED_BY, px(0.0));
    window.press_and_drag(start, target);
    window.let_go_at(target);
    window.place_of("divider") != place_before
}

fn assert_covers_divider(window: &mut WindowTester<'_>, popup: &str) {
    let covered = put_divider_under(window, popup);
    assert!(!reacts_to_pointer_at(window, covered), "{popup}");
    assert!(!moves_when_dragged_from(window, covered), "{popup}");
}

#[gpui::test]
fn a_divider_reacts_and_moves_from_its_margin_on_both_sides(cx: &mut TestAppContext) {
    let mut window = split_window(cx);
    for from_line in [-INSIDE_THE_MARGIN, INSIDE_THE_MARGIN] {
        let start = window.place_of("divider").center() + point(from_line, px(0.0));
        assert!(reacts_to_pointer_at(&mut window, start), "{from_line}");
        assert!(moves_when_dragged_from(&mut window, start), "{from_line}");
    }
}

#[gpui::test]
fn a_divider_does_not_react_under_an_open_list(cx: &mut TestAppContext) {
    let mut window = split_window(cx);
    window.change(Application::switch_tab_bar);
    let lists = [
        (OpenList::CommandPalette, "command-palette-list"),
        (OpenList::Notices, "notice-list"),
        (OpenList::Layouts, "layouts-list"),
        (OpenList::Snapshots, "snapshots-list"),
    ];
    for (list, name) in lists {
        window.change(|application, cx| application.switch_list(list, cx));
        assert_covers_divider(&mut window, name);
        window.change(|application, cx| application.switch_list(list, cx));
    }
}

#[gpui::test]
fn a_divider_does_not_react_through_the_veil_of_the_palette(cx: &mut TestAppContext) {
    let mut window = split_window(cx);
    window.change(|application, cx| application.switch_list(OpenList::CommandPalette, cx));
    let divider = window.place_of("divider");
    let below_the_palette = point(divider.center().x, divider.bottom() - INSIDE_THE_MARGIN);

    assert!(!reacts_to_pointer_at(&mut window, below_the_palette));
    assert!(!moves_when_dragged_from(&mut window, below_the_palette));
}

#[gpui::test]
fn a_divider_does_not_react_under_an_alert_card_or_a_message(cx: &mut TestAppContext) {
    let mut window = split_window(cx);
    let hidden_pane = window.focused_pane();
    window.change(Application::open_default_tab);
    window.split_to_the_right();
    window.receive(agent_event(hidden_pane, AgentStatus::NeedsYou));
    window.receive(notice_event(hidden_pane, NoticeKind::NeedsYou));
    window.change(|application, cx| application.show_note("Copied", cx));

    assert_covers_divider(&mut window, "feedback");
    let card = format!("popup-{}", hidden_pane.number());
    assert_covers_divider(&mut window, &card);
}

#[gpui::test]
fn a_divider_does_not_react_under_the_settings_of_a_narrow_window(cx: &mut TestAppContext) {
    let mut window = split_window(cx);
    window.cx.simulate_resize(size(NARROW_WIDTH, WINDOW_HEIGHT));
    window.change(|application, cx| application.open_settings(SettingsPage::General, cx));

    assert_covers_divider(&mut window, "settings-panel");
}

#[gpui::test]
fn a_divider_does_not_react_under_a_dialog(cx: &mut TestAppContext) {
    let mut window = split_window(cx);
    let pane = window.focused_pane();
    window.receive(repository_event(pane, main_checkout()));
    open_dialog(&mut window);

    assert_covers_divider(&mut window, "make-worktree");
}

#[gpui::test]
fn the_completions_in_a_pane_without_padding_stay_clear_of_the_divider(cx: &mut TestAppContext) {
    let setup = SampleSetup {
        settings: settings_without_pane_padding(),
        ..SampleSetup::default()
    };
    let mut window = WindowTester::open(setup, cx);
    let left_pane = window.focused_pane();
    window.split_to_the_right();
    let screen = with_completions(1, &["checkout", "cherry", "check"]);

    window.receive(Event::Pane {
        pane: left_pane,
        event: PaneEvent::ScreenChanged(Arc::new(screen)),
    });

    let completions = window.place_of("completion-list");
    let divider = window.place_of("divider");
    assert!(!completions.intersects(&divider));
}
