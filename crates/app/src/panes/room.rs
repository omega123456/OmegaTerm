use gpui::{Font, Pixels, Size, Window, font, px, size};
use omegaterm_engine::contract::settings::LookSettings;
use omegaterm_engine::contract::snapshot::PaneSize;
use omegaterm_engine::workspace::tab_room::{CellSpan, TabRoom};

use crate::application::state::Application;
use crate::tab_bar::ICON_ONLY_WIDTH;
use crate::window::title_bar::TITLE_BAR_HEIGHT;

use super::divider::DIVIDER_WIDTH;
use super::pane_header::HEADER_HEIGHT;

const WIDTH_CHARACTER: char = '0';
const WIDTH_WITHOUT_FONT: f32 = 0.6;
const BOTH_SIDES: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellSize {
    pub width: Pixels,
    pub height: Pixels,
}

impl CellSize {
    pub fn measure(look: &LookSettings, window: &Window) -> Self {
        let font_size = Pixels::from(look.font_size);
        let text_system = window.text_system();
        let font = text_system.resolve_font(&terminal_font(look));
        let width = text_system
            .advance(font, font_size, WIDTH_CHARACTER)
            .map_or(font_size * WIDTH_WITHOUT_FONT, |advance| advance.width);
        Self {
            width: width.max(px(1.0)),
            height: Pixels::from(look.font_size * look.line_height).max(px(1.0)),
        }
    }

    pub fn pane_size(self, room: Size<Pixels>) -> PaneSize {
        PaneSize {
            columns: whole_cells(room.width / self.width),
            rows: whole_cells(room.height / self.height),
        }
    }
}

fn whole_cells(cells: f32) -> u16 {
    let cells = usize::from(px(cells.max(1.0)));
    u16::try_from(cells).unwrap_or(u16::MAX)
}

pub fn terminal_font(look: &LookSettings) -> Font {
    font(look.font_family.clone())
}

pub fn space_for_panes(window: &Window, application: &Application) -> Size<Pixels> {
    let whole = window.viewport_size();
    let tab_bar = match application.has_icon_only_tab_bar() {
        true => px(ICON_ONLY_WIDTH),
        false => Pixels::from(application.workspace().layout().tab_bar.width),
    };
    size(
        (whole.width - tab_bar).max(px(0.0)),
        (whole.height - px(TITLE_BAR_HEIGHT)).max(px(0.0)),
    )
}

pub fn tab_room(space: Size<Pixels>, look: &LookSettings, window: &Window) -> TabRoom {
    let cell = CellSize::measure(look, window);
    let padding = px(f32::from(look.pane_padding) * BOTH_SIDES);
    let lost_width = padding + px(DIVIDER_WIDTH);
    let lost_height = padding + px(DIVIDER_WIDTH + HEADER_HEIGHT);
    TabRoom {
        whole_tab: CellSpan {
            columns: f64::from(space.width / cell.width),
            rows: f64::from(space.height / cell.height),
        },
        lost_in_each_pane: CellSpan {
            columns: f64::from(lost_width / cell.width),
            rows: f64::from(lost_height / cell.height),
        },
    }
}
