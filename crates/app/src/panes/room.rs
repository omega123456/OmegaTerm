use gpui::{Pixels, Size, Window, px, size};
use omegaterm_engine::contract::settings::LookSettings;
use omegaterm_engine::workspace::tab_room::{CellSpan, TabRoom};

use crate::application::state::Application;
use crate::settings_panel::width_taken_by_settings;
use crate::tab_bar::ICON_ONLY_WIDTH;
use crate::terminal_pane::cell_metrics::CellMetrics;
use crate::window::title_bar::TITLE_BAR_HEIGHT;

use super::divider::DIVIDER_WIDTH;
use super::pane_header::HEADER_HEIGHT;

const BOTH_SIDES: f32 = 2.0;

pub fn space_for_panes(window: &Window, application: &Application) -> Size<Pixels> {
    let whole = window.viewport_size();
    let tab_bar = match application.has_icon_only_tab_bar() {
        true => px(ICON_ONLY_WIDTH),
        false => Pixels::from(application.workspace().layout().tab_bar.width),
    };
    let settings = width_taken_by_settings(application);
    size(
        (whole.width - tab_bar - settings).max(px(0.0)),
        (whole.height - px(TITLE_BAR_HEIGHT)).max(px(0.0)),
    )
}

pub fn tab_room(space: Size<Pixels>, look: &LookSettings, window: &Window) -> TabRoom {
    let cell = CellMetrics::measure(look, window);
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
