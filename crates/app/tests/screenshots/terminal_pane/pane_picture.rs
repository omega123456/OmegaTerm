use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{App, AppContext as _, Entity, Focusable as _, Pixels, Size, Window, px, size};
use gpui_component::Root;
use image::{RgbaImage, imageops};
use omegaterm_app::app_zoom::AppZoom;
use omegaterm_app::terminal_pane::cell_metrics::CellMetrics;
use omegaterm_app::terminal_pane::messages::{MatchKeys, PaneLook, PaneSetup};
use omegaterm_app::terminal_pane::pane::TerminalPane;
use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::settings::{LookSettings, Settings};
use omegaterm_engine::contract::shells::CommandLineKind;
use omegaterm_engine::contract::snapshot::PaneSnapshot;
use omegaterm_engine::settings::themes::theme_palette;

use crate::support::{Screen, USUAL_SCALE_FACTOR};

const WIDTH: Pixels = px(560.0);
const CALCULATION_ERROR: f32 = 0.01;

type Preparation = Box<dyn FnOnce(&Entity<TerminalPane>, &mut Window, &mut App)>;

pub struct PanePicture {
    height: Pixels,
    snapshot: PaneSnapshot,
    look: LookSettings,
    scale_factor: f32,
    preparation: Preparation,
}

pub struct MeasuredPicture {
    picture: RgbaImage,
    padding: u32,
    cell_width: u32,
    cell_height: u32,
}

impl MeasuredPicture {
    pub fn cell(&self, row: u32, column: u32) -> RgbaImage {
        let left = self.padding + column * self.cell_width;
        let top = self.padding + row * self.cell_height;
        imageops::crop_imm(&self.picture, left, top, self.cell_width, self.cell_height).to_image()
    }
}

fn whole_number(length: Pixels) -> u32 {
    u32::try_from(usize::from(px(length.as_f32().round()))).unwrap()
}

fn whole_device_pixels(length: Pixels, scale_factor: f32) -> u32 {
    let device_pixels = length * scale_factor;
    let distance = (device_pixels.as_f32() - device_pixels.as_f32().round()).abs();
    assert!(
        distance < CALCULATION_ERROR,
        "{length} is between two pixels at scale {scale_factor}"
    );
    whole_number(device_pixels)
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

    pub fn take_measured(self) -> MeasuredPicture {
        let look = self.look.clone();
        let scale_factor = self.scale_factor;
        let padding = AppZoom::of(&look).enlarge(px(f32::from(look.pane_padding)));
        let measured = Rc::new(Cell::new(None));
        let tell_metrics = Rc::clone(&measured);
        let picture = self
            .after(move |_, window, _| {
                window.set_scale_factor(scale_factor);
                tell_metrics.set(Some(CellMetrics::measure(&look, window)));
            })
            .take();
        let metrics = measured.get().unwrap();
        MeasuredPicture {
            picture,
            padding: whole_number(padding * scale_factor),
            cell_width: whole_device_pixels(metrics.width, scale_factor),
            cell_height: whole_device_pixels(metrics.height, scale_factor),
        }
    }

    fn build(self, window: &mut Window, cx: &mut App) -> Entity<Root> {
        window.set_rem_size(AppZoom::of(&self.look).rem_size());
        let palette = theme_palette(self.look.theme);
        let settings = Settings {
            look: self.look,
            ..Settings::default()
        };
        let setup = PaneSetup {
            look: PaneLook {
                settings: Arc::new(settings),
                palette: Arc::new(palette),
                match_keys: MatchKeys::default(),
                scroll_to_bottom_keys: None,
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
