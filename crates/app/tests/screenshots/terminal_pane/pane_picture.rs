use std::rc::Rc;
use std::sync::Arc;

use gpui::{App, AppContext as _, Entity, Focusable as _, Pixels, Size, Window, px, size};
use gpui_component::Root;
use image::RgbaImage;
use omegaterm_app::app_zoom::AppZoom;
use omegaterm_app::terminal_pane::messages::{PaneLook, PaneSetup};
use omegaterm_app::terminal_pane::pane::TerminalPane;
use omegaterm_engine::contract::colours::ColourPalette;
use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::settings::{LookSettings, Settings};
use omegaterm_engine::contract::shells::CommandLineKind;
use omegaterm_engine::contract::snapshot::PaneSnapshot;

use crate::support::{Screen, USUAL_SCALE_FACTOR};

const WIDTH: Pixels = px(560.0);

type Preparation = Box<dyn FnOnce(&Entity<TerminalPane>, &mut Window, &mut App)>;

pub struct PanePicture {
    height: Pixels,
    snapshot: PaneSnapshot,
    look: LookSettings,
    scale_factor: f32,
    preparation: Preparation,
}

impl PanePicture {
    pub fn new(height: Pixels, snapshot: PaneSnapshot) -> Self {
        Self {
            height,
            snapshot,
            look: LookSettings::default(),
            scale_factor: USUAL_SCALE_FACTOR,
            preparation: Box::new(|_, _, _| {}),
        }
    }

    pub fn with_look(mut self, look: LookSettings) -> Self {
        self.look = look;
        self
    }

    pub const fn at_scale_factor(mut self, scale_factor: f32) -> Self {
        self.scale_factor = scale_factor;
        self
    }

    pub fn after(
        mut self,
        preparation: impl FnOnce(&Entity<TerminalPane>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.preparation = Box::new(preparation);
        self
    }

    pub fn take(self) -> RgbaImage {
        let zoom = AppZoom::of(&self.look);
        let window_size: Size<Pixels> = size(zoom.enlarge(WIDTH), zoom.enlarge(self.height));
        let mut screen = Screen::new();
        screen.use_scale_factor(self.scale_factor);
        screen.show(window_size, |window, cx| self.build(window, cx))
    }

    fn build(self, window: &mut Window, cx: &mut App) -> Entity<Root> {
        window.set_rem_size(AppZoom::of(&self.look).rem_size());
        let settings = Settings {
            look: self.look,
            ..Settings::default()
        };
        let setup = PaneSetup {
            look: PaneLook {
                settings: Arc::new(settings),
                palette: Arc::new(ColourPalette::default()),
            },
            command_line: CommandLineKind::HiddenFish,
            send_request: Rc::new(|_| {}),
        };
        let pane = cx.new(|cx| TerminalPane::new(setup, window, cx));
        window.activate_window();
        pane.focus_handle(cx).focus(window, cx);
        pane.update(cx, |pane, cx| {
            pane.receive(PaneEvent::ScreenChanged(Arc::new(self.snapshot)), cx);
        });
        (self.preparation)(&pane, window, cx);
        cx.new(|cx| Root::new(pane, window, cx))
    }
}
