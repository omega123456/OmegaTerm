use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    AppContext as _, Bounds, Entity, Pixels, TestAppContext, TestDispatcher, VisualTestContext, px,
    size,
};
use gpui_component::Root;
use gpui_platform_apple::AppleTextSystem;
use omegaterm_app::application;
use omegaterm_app::application::state::Application;
use omegaterm_app::main_window::MainWindow;
use omegaterm_engine::contract::activity::{PaneActivity, RunningCommand};
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::settings::{LookSettings, Settings};

use crate::sample_events::agent_event;
use crate::sample_window::{SampleWindow, two_panes};

const SEED: u64 = 0;
const HALF: f64 = 0.5;
const WINDOW_HEIGHT: Pixels = px(660.0);
const WINDOW_WIDTHS: [Pixels; 4] = [px(2400.0), px(1100.0), px(760.0), px(620.0)];
const NARROWEST_WINDOW: u16 = 600;
const WIDEST_WINDOW: u16 = 1300;
const USUAL_TIMES: [u64; 8] = [1, 59, 60, 107, 599, 1688, 3600, 10_000];
const PARTS: [&str; 5] = [
    "header-title",
    "header-project",
    "header-branch",
    "split_right",
    "pane-more",
];

struct MeasuredHeaders {
    application: Entity<Application>,
    panes: Vec<PaneId>,
    cx: VisualTestContext,
}

impl MeasuredHeaders {
    fn with_real_letters() -> Self {
        let text_system = Arc::new(AppleTextSystem::new());
        let mut cx =
            TestAppContext::build_with_text_system(TestDispatcher::new(SEED), None, text_system);
        cx.update(application::prepare);
        cx.update(|cx| cx.set_reduce_motion(true));
        let sample = SampleWindow {
            settings: Settings::default(),
            shown_panes: two_panes(HALF),
        };
        let application = cx.update(|cx| sample.open(cx));
        let panes = cx.read(|cx| application.read(cx).workspace().visible_panes());
        let agents = panes
            .iter()
            .map(|pane| agent_event(*pane, AgentStatus::Working))
            .collect();
        application.update(&mut cx, |application, cx| {
            application.receive_all(agents, cx);
        });
        let shown = application.clone();
        let window = cx.open_window(size(WINDOW_WIDTHS[0], WINDOW_HEIGHT), |window, cx| {
            let main_window = cx.new(|cx| MainWindow::new(&shown, window, cx));
            Root::new(main_window, window, cx)
        });
        Self {
            application,
            panes,
            cx: VisualTestContext::from_window(window.into(), &cx),
        }
    }

    fn use_zoom(&mut self, app_zoom: u16) {
        let settings = Settings {
            look: LookSettings {
                app_zoom,
                ..LookSettings::default()
            },
            ..Settings::default()
        };
        self.application.update(&mut self.cx, |application, cx| {
            application.receive(Event::SettingsChanged(Arc::new(settings)), cx);
        });
        self.cx.run_until_parked();
    }

    fn use_width(&self, width: Pixels) {
        self.cx.simulate_resize(size(width, WINDOW_HEIGHT));
        self.cx.run_until_parked();
    }

    fn place_of(&mut self, part: &str, pane: PaneId) -> Option<Bounds<Pixels>> {
        self.cx.debug_bounds(format!("{part}-{pane}").leak())
    }

    fn run_command_for(&mut self, seconds: u64) {
        let command = RunningCommand {
            text: Some("cargo test".into()),
            started: Instant::now()
                .checked_sub(Duration::from_secs(seconds))
                .unwrap(),
        };
        let running = PaneEvent::ActivityChanged(PaneActivity::Running(command));
        let events = self.panes.iter().flat_map(|pane| {
            [PaneEvent::AgentChanged(None), running.clone()]
                .map(|event| Event::Pane { pane: *pane, event })
        });
        let events = events.collect();
        self.application.update(&mut self.cx, |application, cx| {
            application.receive_all(events, cx);
        });
        self.cx.run_until_parked();
    }

    fn places(&mut self) -> Vec<Option<Bounds<Pixels>>> {
        self.panes
            .clone()
            .into_iter()
            .flat_map(|pane| PARTS.map(|part| (part, pane)))
            .map(|(part, pane)| self.place_of(part, pane))
            .collect()
    }

    fn places_with_active(&mut self, position: usize) -> Vec<Option<Bounds<Pixels>>> {
        let pane = self.panes[position];
        self.application.update(&mut self.cx, |application, cx| {
            application.focus_pane(pane, cx);
        });
        self.cx.run_until_parked();
        self.places()
    }
}

#[test]
fn a_change_of_focus_moves_no_text_at_any_width_or_zoom_step() {
    let mut headers = MeasuredHeaders::with_real_letters();

    for step in LookSettings::APP_ZOOM_STEPS {
        headers.use_zoom(step);
        for width in WINDOW_WIDTHS {
            headers.use_width(width);

            let with_first_active = headers.places_with_active(0);
            let with_second_active = headers.places_with_active(1);

            assert_eq!(with_first_active, with_second_active, "{width} at {step}%");
        }
    }
}

fn narrower_and_narrower(step: usize) -> impl Iterator<Item = Pixels> {
    (NARROWEST_WINDOW..=WIDEST_WINDOW)
        .rev()
        .step_by(step)
        .map(|width| px(f32::from(width)))
}

#[test]
fn the_buttons_never_shorten_a_project_drawn_with_real_letters() {
    let mut headers = MeasuredHeaders::with_real_letters();
    let pane = headers.panes[1];
    let whole_project = headers.place_of("header-project", pane).unwrap().size.width;
    let mut has_shown_buttons = false;

    for width in narrower_and_narrower(3) {
        headers.use_width(width);
        let project = headers.place_of("header-project", pane).unwrap().size.width;
        let shows_buttons = headers.place_of("split_right", pane).is_some();
        has_shown_buttons |= shows_buttons;
        assert!(!shows_buttons || project == whole_project, "at {width}");
    }
    assert!(has_shown_buttons);
    assert_eq!(headers.place_of("split_right", pane), None);
}

#[test]
fn a_running_time_moves_nothing_drawn_with_real_letters() {
    let mut headers = MeasuredHeaders::with_real_letters();

    for width in narrower_and_narrower(25) {
        headers.use_width(width);
        let places = USUAL_TIMES.map(|seconds| {
            headers.run_command_for(seconds);
            headers.places()
        });
        let is_calm = places.iter().all(|place| *place == places[0]);
        assert!(is_calm, "at {width}: {places:?}");
    }
}
