use std::rc::Rc;
use std::sync::Arc;

use gpui::{App, AppContext as _, Entity, Focusable as _, Pixels, Size, Window, px, size};
use gpui_component::Root;
use image::RgbaImage;
use omegaterm_app::terminal_pane::messages::{PaneLook, PaneSetup};
use omegaterm_app::terminal_pane::pane::TerminalPane;
use omegaterm_engine::contract::colours::ColourPalette;
use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::shells::CommandLineKind;
use omegaterm_engine::contract::snapshot::PaneSnapshot;

use crate::support::Screen;

const WIDTH: Pixels = px(560.0);

type Preparation = Box<dyn FnOnce(&Entity<TerminalPane>, &mut Window, &mut App)>;

pub struct PanePicture {
    height: Pixels,
    snapshot: PaneSnapshot,
    preparation: Preparation,
}

impl PanePicture {
    pub fn new(height: Pixels, snapshot: PaneSnapshot) -> Self {
        Self {
            height,
            snapshot,
            preparation: Box::new(|_, _, _| {}),
        }
    }

    pub fn after(
        mut self,
        preparation: impl FnOnce(&Entity<TerminalPane>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.preparation = Box::new(preparation);
        self
    }

    pub fn take(self) -> RgbaImage {
        let window_size: Size<Pixels> = size(WIDTH, self.height);
        Screen::new().show(window_size, |window, cx| self.build(window, cx))
    }

    fn build(self, window: &mut Window, cx: &mut App) -> Entity<Root> {
        let setup = PaneSetup {
            look: PaneLook {
                settings: Arc::default(),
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
