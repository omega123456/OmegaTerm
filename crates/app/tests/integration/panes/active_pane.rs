use std::sync::Arc;

use gpui::{Bounds, Pixels, TestAppContext, px, size};
use omegaterm_app::app_zoom::AppZoom;
use omegaterm_app::application::events::{ApplicationEvent, RenamedItem};
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::settings::{LookSettings, Settings};
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{agent_event, branch_event, project_event};
use crate::support::window_tester::WindowTester;

const HALF_A_PIXEL: Pixels = px(0.5);
const MARK_WIDTH: Pixels = px(2.0);
const MARK_HEIGHT: Pixels = px(20.0);
const MARK_INSET: Pixels = px(6.0);
const MARK: &str = "pane-mark";
const QUIET_MARK: &str = "quiet-pane-mark";
const TEXTS_AND_BUTTONS: [&str; 8] = [
    "header-picture",
    "header-title",
    "header-quiet",
    "header-branch",
    "split_right",
    "split_down",
    "zoom",
    "pane-more",
];

struct TwoPanes<'test> {
    window: WindowTester<'test>,
    left: PaneId,
    right: PaneId,
}

impl<'test> TwoPanes<'test> {
    fn open(cx: &'test mut TestAppContext) -> Self {
        let mut window = WindowTester::open(SampleSetup::default(), cx);
        window.cx.update(|_, cx| cx.set_reduce_motion(true));
        let left = window.focused_pane();
        window.split_to_the_right();
        let right = window.focused_pane();
        for pane in [left, right] {
            window.receive(project_event(pane, "shop"));
            window.receive(branch_event(pane, "main"));
        }
        Self {
            window,
            left,
            right,
        }
    }

    fn panes_with(&mut self, mark: &str) -> Vec<PaneId> {
        [self.left, self.right]
            .into_iter()
            .filter(|pane| self.window.is_on_screen(&format!("{mark}-{pane}")))
            .collect()
    }

    fn assert_only_marked(&mut self, pane: PaneId) {
        assert_eq!(self.panes_with(MARK), [pane]);
        assert_eq!(self.panes_with(QUIET_MARK), []);
    }

    fn focus(&mut self, pane: PaneId) {
        self.window
            .change(|application, cx| application.focus_pane(pane, cx));
    }

    fn use_zoom(&mut self, app_zoom: u16) -> AppZoom {
        let settings = Settings {
            look: LookSettings {
                app_zoom,
                ..LookSettings::default()
            },
            ..Settings::default()
        };
        let zoom = AppZoom::of(&settings.look);
        self.window
            .receive(Event::SettingsChanged(Arc::new(settings)));
        zoom
    }

    fn places_in_headers(&mut self) -> Vec<Bounds<Pixels>> {
        [self.left, self.right]
            .into_iter()
            .flat_map(|pane| TEXTS_AND_BUTTONS.map(|part| format!("{part}-{pane}")))
            .map(|part| self.window.place_of(&part))
            .collect()
    }
}

fn assert_close(measured: Pixels, wanted: Pixels) {
    let difference = (measured - wanted).abs();
    assert!(difference <= HALF_A_PIXEL, "{measured} is not {wanted}");
}

#[gpui::test]
fn a_single_pane_has_no_mark(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();

    assert!(!window.is_on_screen(&format!("{MARK}-{pane}")));
    assert!(!window.is_on_screen(&format!("{QUIET_MARK}-{pane}")));
}

#[gpui::test]
fn the_mark_follows_a_click(cx: &mut TestAppContext) {
    let mut panes = TwoPanes::open(cx);
    let (left, right) = (panes.left, panes.right);
    panes.assert_only_marked(right);

    panes.window.click(&format!("pane-{left}"));

    panes.assert_only_marked(left);
}

#[gpui::test]
fn the_mark_follows_the_shortcuts(cx: &mut TestAppContext) {
    let mut panes = TwoPanes::open(cx);
    let (left, right) = (panes.left, panes.right);

    panes.window.press_shortcut(ShortcutAction::FocusLeft);
    panes.assert_only_marked(left);

    panes.window.press_shortcut(ShortcutAction::FocusRight);
    panes.assert_only_marked(right);
}

#[gpui::test]
fn closing_the_active_pane_marks_the_next_one_until_one_is_left(cx: &mut TestAppContext) {
    let mut panes = TwoPanes::open(cx);
    let (left, right) = (panes.left, panes.right);
    panes.window.split_to_the_right();
    assert_eq!(panes.panes_with(MARK), []);

    panes.window.press_shortcut(ShortcutAction::ClosePane);
    panes.assert_only_marked(right);

    panes.window.press_shortcut(ShortcutAction::ClosePane);
    assert_eq!(panes.window.focused_pane(), left);
    assert_eq!(panes.panes_with(MARK), []);
}

#[gpui::test]
fn a_zoomed_pane_keeps_the_mark(cx: &mut TestAppContext) {
    let mut panes = TwoPanes::open(cx);
    let left = panes.left;

    panes.window.click(&format!("zoom-{left}"));
    assert_eq!(panes.window.shown_tab().zoomed_pane, Some(left));
    panes.assert_only_marked(left);

    panes.window.click(&format!("zoom-{left}"));
    assert_eq!(panes.window.shown_tab().zoomed_pane, None);
    panes.assert_only_marked(left);
}

#[gpui::test]
fn the_mark_is_quiet_while_the_window_is_in_the_background(cx: &mut TestAppContext) {
    let mut panes = TwoPanes::open(cx);
    let right = panes.right;

    panes.window.go_to_the_background();
    assert_eq!(panes.panes_with(QUIET_MARK), [right]);
    assert_eq!(panes.panes_with(MARK), []);

    panes.window.come_to_the_front();
    panes.assert_only_marked(right);
}

#[gpui::test]
fn the_mark_stays_while_the_keyboard_is_somewhere_else(cx: &mut TestAppContext) {
    let mut panes = TwoPanes::open(cx);
    let right = panes.right;
    let tab = panes.window.shown_tab().id;

    panes.window.press_shortcut(ShortcutAction::Find);
    assert!(panes.window.has_keyboard_on("Find in this pane"));
    panes.assert_only_marked(right);

    panes.window.click("settings");
    assert!(!panes.window.has_keyboard_on("Find in this pane"));
    panes.assert_only_marked(right);

    panes.window.click("close-settings");
    panes.window.change(|_, cx| {
        cx.emit(ApplicationEvent::RenamingWanted(RenamedItem::Tab(tab)));
    });
    assert!(panes.window.is_on_screen("name-field"));
    panes.assert_only_marked(right);

    panes.window.change(Application::quit_when_agreed);
    panes.assert_only_marked(right);
}

#[gpui::test]
fn the_mark_lies_at_the_left_edge_of_the_header_at_every_zoom_step(cx: &mut TestAppContext) {
    let mut panes = TwoPanes::open(cx);
    let right = panes.right;

    for step in LookSettings::APP_ZOOM_STEPS {
        let zoom = panes.use_zoom(step);

        let header = panes.window.place_of(&format!("pane-header-{right}"));
        let mark = panes.window.place_of(&format!("{MARK}-{right}"));

        assert_close(mark.left(), header.left());
        assert_close(mark.size.width, zoom.enlarge(MARK_WIDTH));
        assert_close(mark.size.height, zoom.enlarge(MARK_HEIGHT));
        assert_close(mark.top() - header.top(), zoom.enlarge(MARK_INSET));
        assert_close(header.bottom() - mark.bottom(), zoom.enlarge(MARK_INSET));
    }
}

#[gpui::test]
fn nothing_in_the_headers_moves_when_the_focus_changes(cx: &mut TestAppContext) {
    let mut panes = TwoPanes::open(cx);
    for pane in [panes.left, panes.right] {
        panes.window.receive(agent_event(pane, AgentStatus::Idle));
    }
    let roomy_window = size(px(2400.0), px(760.0));
    panes.window.cx.simulate_resize(roomy_window);

    for step in LookSettings::APP_ZOOM_STEPS {
        panes.use_zoom(step);
        panes.focus(panes.left);
        let places = panes.places_in_headers();

        panes.focus(panes.right);

        assert_eq!(panes.places_in_headers(), places, "at {step}%");
    }
}

#[gpui::test]
fn only_the_active_pane_is_described_as_active(cx: &mut TestAppContext) {
    let mut panes = TwoPanes::open(cx);
    let described_panes = |panes: &mut TwoPanes<'_>| {
        panes
            .window
            .accessible_elements()
            .into_iter()
            .filter(|element| element.role() == "Region")
            .filter(|element| *element.state("description") == "Active pane")
            .count()
    };
    assert_eq!(described_panes(&mut panes), 1);

    panes.window.press_shortcut(ShortcutAction::ClosePane);

    assert_eq!(described_panes(&mut panes), 0);
}
