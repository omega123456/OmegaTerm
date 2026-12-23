use gpui::{App, Hsla, black, px, transparent_black};
use gpui_component::scroll::ScrollbarMode;
use gpui_component::theme::{Theme, ThemeColor, ThemeMode};

use crate::app_zoom::AppZoom;

use super::control_colours::ControlColours;
use super::window_colours::WindowColours;

const DARK_LIGHTNESS: f32 = 0.5;
const CONTROL_RADIUS: f32 = 6.0;
const SURFACE_RADIUS: f32 = 8.0;

pub fn use_colours(colours: &WindowColours, cx: &mut App) {
    cx.set_global(*colours);
    Theme::change(mode_for(colours.terminal), None, cx);
    Theme::set_scrollbar_mode(ScrollbarMode::Scrolling, cx);
    Theme::update(cx, |theme| {
        use_text_colours(&mut theme.colors, colours);
        use_surface_colours(&mut theme.colors, colours);
        use_button_colours(&mut theme.colors, colours);
    });
}

pub fn use_zoom(zoom: AppZoom, cx: &mut App) {
    Theme::update(cx, |theme| {
        theme.font_size = zoom.rem_size();
        theme.radius = zoom.enlarge(px(CONTROL_RADIUS));
        theme.radius_lg = zoom.enlarge(px(SURFACE_RADIUS));
    });
}

fn mode_for(background: Hsla) -> ThemeMode {
    if background.l < DARK_LIGHTNESS {
        return ThemeMode::Dark;
    }
    ThemeMode::Light
}

fn use_text_colours(theme: &mut ThemeColor, colours: &WindowColours) {
    theme.foreground = colours.ink;
    theme.muted_foreground = colours.quiet;
    theme.popover_foreground = colours.ink;
    theme.accent_foreground = colours.ink;
    theme.caret = colours.accent;
    theme.link = colours.accent;
    theme.selection = colours.selected_text;
}

fn use_surface_colours(theme: &mut ThemeColor, colours: &WindowColours) {
    theme.background = transparent_black();
    theme.popover = colours.raised;
    theme.accent = colours.hover;
    theme.muted = colours.hover;
    theme.border = colours.line;
    theme.input = colours.line;
    theme.ring = colours.accent;
    theme.overlay = colours.floating.veil;
    theme.title_bar = colours.see_through.tab_bar;
    theme.title_bar_border = colours.line;
    theme.scrollbar = transparent_black();
    theme.scrollbar_thumb = colours.scrollbar_thumb;
    theme.scrollbar_thumb_hover = colours.scrollbar_thumb_pointed_at;
    theme.progress_bar = colours.accent;
    theme.slider_bar = colours.accent;
    theme.slider_thumb = colours.ink;
    theme.tab_bar_segmented = colours.hover;
    theme.tab_foreground = colours.quiet;
    theme.tab_active = colours.hover;
    theme.tab_active_foreground = colours.ink;
    theme.window_border = black().opacity(0.0);
}

fn use_button_colours(theme: &mut ThemeColor, colours: &WindowColours) {
    let ControlColours {
        pointed_at,
        main,
        dangerous,
        ..
    } = colours.controls;
    theme.primary = main.resting;
    theme.primary_foreground = main.label;
    theme.primary_hover = main.pointed_at;
    theme.primary_active = main.pressed;
    theme.secondary = colours.raised;
    theme.secondary_foreground = colours.ink;
    theme.secondary_hover = pointed_at;
    theme.secondary_active = colours.terminal;
    theme.danger = dangerous.resting;
    theme.danger_foreground = dangerous.label;
    theme.danger_hover = dangerous.pointed_at;
    theme.danger_active = dangerous.pressed;
}
