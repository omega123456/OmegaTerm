use gpui::{
    Div, InteractiveElement as _, Role, SharedString, Stateful, StatefulInteractiveElement as _,
    StyleRefinement, Styled as _, div,
};

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::window::click_look::{ClickLook, ReactsToClicks as _, edge_inside};
use crate::window::controls::focus_outline;
use crate::window::revealing::ScrollsIntoView as _;

pub const SELECTED_TINT: f32 = 0.08;
const SELECTED_EDGE_STRENGTH: f32 = 0.55;
const CORNER: f32 = 8.0;

pub struct PopupRow {
    pub selector: String,
    pub accessible_name: SharedString,
    pub is_selected: bool,
}

impl PopupRow {
    pub fn drawn(self, colours: &WindowColours) -> Stateful<Div> {
        let Self {
            selector,
            accessible_name,
            is_selected,
        } = self;
        let row = div()
            .id(selector.clone())
            .debug_selector(move || selector)
            .role(Role::Button)
            .aria_label(accessible_name)
            .aria_selected(is_selected)
            .scrolls_into_view()
            .flex()
            .flex_none()
            .items_center()
            .rounded(sized(CORNER));
        if is_selected {
            return looks_selected(row, colours);
        }
        row.reacts_to_clicks(row_click_look(colours))
    }
}

fn looks_selected(row: Stateful<Div>, colours: &WindowColours) -> Stateful<Div> {
    let fill = colours.tab_bar.blend(colours.accent.opacity(SELECTED_TINT));
    let edge = colours.accent.opacity(SELECTED_EDGE_STRENGTH);
    row.bg(fill)
        .shadow(vec![edge_inside(edge)])
        .cursor_pointer()
}

fn row_click_look(colours: &WindowColours) -> ClickLook {
    ClickLook {
        pointed_at: StyleRefinement::default().bg(colours.tab_bar.blend(colours.hover)),
        pressed: StyleRefinement::default()
            .bg(colours.terminal)
            .shadow(focus_outline(colours)),
    }
}
