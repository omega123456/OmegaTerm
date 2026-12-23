use std::sync::Arc;

use gpui::{
    AppContext as _, Bounds, Entity, Pixels, TestAppContext, TestDispatcher, VisualTestContext, px,
    size,
};
use gpui_component::Root;
use gpui_platform_apple::AppleTextSystem;
use omegaterm_app::application;
use omegaterm_app::application::state::Application;
use omegaterm_app::main_window::MainWindow;
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::settings::{LookSettings, Settings};

use crate::sample_events::agent_event;
use crate::sample_window::{SampleWindow, two_panes};

const SEED: u64 = 0;
const HALF: f64 = 0.5;
const WINDOW_HEIGHT: Pixels = px(660.0);
const WINDOW_WIDTHS: [Pixels; 4] = [px(2400.0), px(1100.0), px(760.0), px(620.0)];
const PARTS: [&str; 4] = [
    "header-title",
    "header-project",
    "header-branch",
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

    fn places_with_active(&mut self, position: usize) -> Vec<Bounds<Pixels>> {
        let pane = self.panes[position];
        self.application.update(&mut self.cx, |application, cx| {
            application.focus_pane(pane, cx);
        });
        self.cx.run_until_parked();
        self.panes
            .clone()
            .into_iter()
            .flat_map(|pane| PARTS.map(|part| format!("{part}-{pane}")))
            .map(|selector| self.cx.debug_bounds(selector.leak()).unwrap())
            .collect()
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
