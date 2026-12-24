use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{Bounds, Pixels, TestAppContext, px, size};
use omegaterm_engine::contract::activity::{PaneActivity, RunningCommand};
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::settings::{LookSettings, Settings};

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{agent_event, branch_event, project_event};
use crate::support::window_tester::WindowTester;

const TOOLS: [&str; 3] = ["split_right", "split_down", "zoom"];
const HEIGHT: f32 = 760.0;
const PROJECT: &str = "omegaTerm";
const BRANCH: &str = "main";
const LONG_PROJECT: &str = "a-project-with-a-name-that-never-ends-because-somebody-liked-words";
const ROOM_FOR_A_LONG_PROJECT: f32 = 160.0;
const NARROWEST_HEADER: f32 = 70.0;
const NARROWEST_WITH_TOOLS: f32 = 280.0;
const NARROWEST_WITH_PICTURE: f32 = 110.0;
const WIDE_WINDOW: f32 = 1600.0;
const ROOM_FOR_EVERYTHING: f32 = 2200.0;
const USUAL_TIMES: [u64; 8] = [1, 59, 60, 69, 70, 599, 3599, 3600];
const PARTS_BESIDE_THE_TIME: [&str; 7] = [
    "header-picture",
    "header-title",
    "header-quiet",
    "header-branch",
    "split_right",
    "zoom",
    "pane-more",
];
const HALF_A_PIXEL: Pixels = px(0.5);

struct HeaderTester<'test> {
    window: WindowTester<'test>,
    pane: PaneId,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Shown {
    branch: bool,
    tools: bool,
    project: bool,
    whole_title: bool,
}

const EVERYTHING: Shown = Shown {
    branch: true,
    tools: true,
    project: true,
    whole_title: true,
};
const NO_BRANCH: Shown = Shown {
    branch: false,
    ..EVERYTHING
};
const NO_TOOLS: Shown = Shown {
    tools: false,
    ..NO_BRANCH
};
const NO_PROJECT: Shown = Shown {
    project: false,
    ..NO_TOOLS
};
const SHORTENED_TITLE: Shown = Shown {
    whole_title: false,
    ..NO_PROJECT
};
const ORDER: [Shown; 5] = [EVERYTHING, NO_BRANCH, NO_TOOLS, NO_PROJECT, SHORTENED_TITLE];

impl<'test> HeaderTester<'test> {
    fn open(cx: &'test mut TestAppContext) -> Self {
        let mut window = WindowTester::open(SampleSetup::default(), cx);
        window.cx.update(|_, cx| cx.set_reduce_motion(true));
        let pane = window.focused_pane();
        window.split_to_the_right();
        Self { window, pane }
    }

    fn with_claude_in(project: &str, cx: &'test mut TestAppContext) -> Self {
        let mut tester = Self::with_a_shell_in(project, cx);
        let working = agent_event(tester.pane, AgentStatus::Working);
        tester.window.receive(working);
        tester
    }

    fn with_a_shell_in(project: &str, cx: &'test mut TestAppContext) -> Self {
        let mut tester = Self::open(cx);
        let pane = tester.pane;
        tester.window.receive(project_event(pane, project));
        tester.window.receive(branch_event(pane, BRANCH));
        tester
    }

    fn run_command_for(&mut self, elapsed: Duration) {
        let command = RunningCommand {
            text: Some("cargo test".into()),
            started: Instant::now().checked_sub(elapsed).unwrap(),
        };
        self.window.receive(Event::Pane {
            pane: self.pane,
            event: PaneEvent::ActivityChanged(PaneActivity::Running(command)),
        });
    }

    fn use_zoom(&mut self, app_zoom: u16) {
        let settings = Settings {
            look: LookSettings {
                app_zoom,
                ..LookSettings::default()
            },
            ..Settings::default()
        };
        self.window
            .receive(Event::SettingsChanged(Arc::new(settings)));
    }

    fn use_window_width(&mut self, width: Pixels) {
        self.window.cx.simulate_resize(size(width, px(HEIGHT)));
        self.window.cx.run_until_parked();
    }

    fn width_of(&mut self, part: &str) -> Pixels {
        self.window
            .place_of(&format!("{part}-{}", self.pane))
            .size
            .width
    }

    fn has_room_for(&mut self, part: &str) -> bool {
        let part = format!("header-{part}-{}", self.pane);
        if !self.window.is_on_screen(&part) {
            return false;
        }
        let title = self.window.place_of(&format!("header-title-{}", self.pane));
        self.window.place_of(&part).top() < title.bottom()
    }

    fn shows_tools(&mut self) -> bool {
        let shown = TOOLS.map(|tool| self.window.is_on_screen(&format!("{tool}-{}", self.pane)));
        assert!(shown == [true; 3] || shown == [false; 3], "{shown:?}");
        shown == [true; 3]
    }

    fn shown_beside(&mut self, whole_title: Pixels) -> Shown {
        Shown {
            branch: self.has_room_for("branch"),
            tools: self.shows_tools(),
            project: self.has_room_for("quiet"),
            whole_title: self.width_of("header-title") >= whole_title - HALF_A_PIXEL,
        }
    }

    fn places_beside_the_time(&mut self) -> Vec<Option<Bounds<Pixels>>> {
        PARTS_BESIDE_THE_TIME
            .map(|part| format!("{part}-{}", self.pane))
            .into_iter()
            .map(|part| {
                let is_drawn = self.window.is_on_screen(&part);
                is_drawn.then(|| self.window.place_of(&part))
            })
            .collect()
    }

    fn assert_everything_stays_inside(&mut self) {
        let header = self.window.place_of(&format!("pane-header-{}", self.pane));
        let more = self.window.place_of(&format!("pane-more-{}", self.pane));
        assert!(more.right() <= header.right());
    }
}

fn place_in_order(shown: Shown) -> usize {
    ORDER
        .iter()
        .position(|step| *step == shown)
        .unwrap_or_else(|| panic!("{shown:?} is not in the order"))
}

fn assert_parts_give_way_in_order(tester: &mut HeaderTester<'_>, widths: &[Pixels]) {
    tester.use_window_width(widths[0]);
    let whole_title = tester.width_of("header-title");
    let whole_project = tester.width_of("header-quiet");
    let mut seen = Vec::new();
    for width in widths {
        tester.use_window_width(*width);
        let shown = tester.shown_beside(whole_title);
        tester.assert_everything_stays_inside();
        let is_project_whole = tester.width_of("header-quiet") >= whole_project - HALF_A_PIXEL;
        assert!(!shown.tools || is_project_whole, "at {width}: {shown:?}");
        seen.push(place_in_order(shown));
    }
    assert!(seen.is_sorted(), "{seen:?}");
    seen.dedup();
    assert_eq!(seen, [0, 1, 2, 3, 4]);
}

fn narrower_and_narrower(from: u16, to: u16, step: usize) -> Vec<Pixels> {
    (to..=from)
        .rev()
        .step_by(step)
        .map(|width| px(f32::from(width)))
        .collect()
}

#[gpui::test]
fn the_parts_of_a_narrow_header_give_way_in_order(cx: &mut TestAppContext) {
    let mut tester = HeaderTester::with_claude_in(PROJECT, cx);

    assert_parts_give_way_in_order(&mut tester, &narrower_and_narrower(1300, 360, 4));
}

#[gpui::test]
fn the_order_is_the_same_at_every_zoom_step(cx: &mut TestAppContext) {
    let mut tester = HeaderTester::with_claude_in(PROJECT, cx);

    for app_zoom in LookSettings::APP_ZOOM_STEPS {
        tester.use_zoom(app_zoom);
        let share = f32::from(app_zoom) / 100.0;
        let widths: Vec<Pixels> = narrower_and_narrower(1300, 360, 26)
            .into_iter()
            .map(|width| width * share)
            .collect();
        assert_parts_give_way_in_order(&mut tester, &widths);
    }
}

#[gpui::test]
fn the_project_of_an_idle_shell_is_shortened_after_the_buttons_are_gone(cx: &mut TestAppContext) {
    let mut tester = HeaderTester::with_a_shell_in(LONG_PROJECT, cx);
    tester.use_window_width(px(ROOM_FOR_EVERYTHING));
    let whole_title = tester.width_of("header-title");
    let mut seen = Vec::new();

    for width in narrower_and_narrower(2200, 700, 10) {
        tester.use_window_width(width);
        tester.assert_everything_stays_inside();
        let shows_branch = tester.has_room_for("branch");
        let shows_tools = tester.shows_tools();
        let title = tester.width_of("header-title");
        let has_whole_title = title >= whole_title - HALF_A_PIXEL;
        assert!(!shows_branch || shows_tools, "at {width}");
        assert!(!shows_branch || has_whole_title, "at {width}");
        assert!(!shows_tools || title >= px(ROOM_FOR_A_LONG_PROJECT));
        seen.push((shows_branch, shows_tools));
    }

    seen.dedup();
    assert_eq!(seen, [(true, true), (false, true), (false, false)]);
}

#[gpui::test]
fn a_short_project_of_an_idle_shell_is_whole_while_the_buttons_show(cx: &mut TestAppContext) {
    let mut tester = HeaderTester::with_a_shell_in(PROJECT, cx);
    tester.use_window_width(px(WIDE_WINDOW));
    let whole_title = tester.width_of("header-title");

    for app_zoom in LookSettings::APP_ZOOM_STEPS {
        tester.use_zoom(app_zoom);
        let share = f32::from(app_zoom) / 100.0;
        for width in narrower_and_narrower(1300, 360, 47) {
            tester.use_window_width(width * share);
            let title = tester.width_of("header-title");
            let is_whole = title >= whole_title * share - px(1.0);
            assert!(!tester.shows_tools() || is_whole, "{title} at {width}");
        }
    }
}

#[gpui::test]
fn the_picture_of_a_header_goes_only_when_the_header_is_very_narrow(cx: &mut TestAppContext) {
    let mut tester = HeaderTester::with_a_shell_in(PROJECT, cx);
    let pane = tester.pane;
    let picture = format!("header-picture-{pane}");
    tester
        .window
        .change(|application, cx| application.focus_pane(pane, cx));
    tester.window.split_to_the_right();
    let mut seen = Vec::new();

    for width in narrower_and_narrower(1300, 360, 20) {
        tester.use_window_width(width);
        let is_shown = tester.window.is_on_screen(&picture);
        let header = tester.width_of("pane-header");
        let has_room = header >= px(NARROWEST_WITH_PICTURE);
        assert_eq!(is_shown, has_room, "at {header}");
        if header >= px(NARROWEST_HEADER) {
            tester.assert_everything_stays_inside();
        }
        seen.push(is_shown);
    }

    seen.dedup();
    assert_eq!(seen, [true, false]);
}

#[gpui::test]
fn a_long_project_keeps_enough_room_beside_the_buttons(cx: &mut TestAppContext) {
    let mut tester = HeaderTester::with_claude_in(LONG_PROJECT, cx);
    tester.use_window_width(px(WIDE_WINDOW));
    let whole_title = tester.width_of("header-title");
    let mut has_shown_both = false;

    for width in narrower_and_narrower(1600, 700, 10) {
        tester.use_window_width(width);
        let shown = tester.shown_beside(whole_title);
        let project = tester.width_of("header-quiet");
        let is_readable = project >= px(ROOM_FOR_A_LONG_PROJECT);
        assert!(!shown.tools || is_readable, "{project} at {width}");
        assert!(shown.project);
        has_shown_both |= shown.tools;
    }

    assert!(has_shown_both);
    assert!(!tester.shows_tools());
}

#[gpui::test]
fn without_a_project_the_buttons_stay_until_the_pane_is_very_narrow(cx: &mut TestAppContext) {
    let mut tester = HeaderTester::open(cx);
    let pane = tester.pane;
    tester.window.receive(Event::Pane {
        pane,
        event: PaneEvent::ProjectChanged(None),
    });
    tester.run_command_for(Duration::from_secs(107));

    for width in narrower_and_narrower(1300, 700, 10) {
        tester.use_window_width(width);
        let pane_width = tester.width_of("pane-header");
        let has_the_usual_room = pane_width > px(NARROWEST_WITH_TOOLS);
        assert_eq!(tester.shows_tools(), has_the_usual_room, "at {pane_width}");
    }
}

#[gpui::test]
fn the_button_for_more_stays_in_the_narrowest_header(cx: &mut TestAppContext) {
    let mut tester = HeaderTester::with_a_shell_in(PROJECT, cx);
    tester.run_command_for(Duration::from_secs(107));

    for app_zoom in LookSettings::APP_ZOOM_STEPS {
        tester.use_zoom(app_zoom);
        let narrowest_header = px(NARROWEST_HEADER * f32::from(app_zoom) / 100.0);
        for width in narrower_and_narrower(1300, 360, 47) {
            tester.use_window_width(width);
            if tester.width_of("pane-header") >= narrowest_header {
                tester.assert_everything_stays_inside();
            }
        }
    }
}

#[gpui::test]
fn a_running_time_that_grows_moves_nothing_else_in_the_header(cx: &mut TestAppContext) {
    let mut tester = HeaderTester::with_a_shell_in(PROJECT, cx);

    for width in narrower_and_narrower(1300, 520, 20) {
        tester.use_window_width(width);
        let places = USUAL_TIMES.map(|seconds| {
            tester.run_command_for(Duration::from_secs(seconds));
            tester.places_beside_the_time()
        });
        let is_calm = places.iter().all(|place| *place == places[0]);
        assert!(is_calm, "at {width}: {places:?}");
    }
}

#[gpui::test]
fn the_focus_changes_nothing_that_a_header_shows(cx: &mut TestAppContext) {
    let mut tester = HeaderTester::with_claude_in(PROJECT, cx);
    let other_pane = tester.window.focused_pane();
    let pane = tester.pane;

    for width in narrower_and_narrower(1300, 520, 5) {
        tester.use_window_width(width);
        let places = [pane, other_pane].map(|focused| {
            tester
                .window
                .change(|application, cx| application.focus_pane(focused, cx));
            tester.places_beside_the_time()
        });
        assert_eq!(places[0], places[1], "at {width}");
    }
}
