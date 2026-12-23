use gpui::{
    AnyElement, App, Div, Entity, Hsla, IntoElement as _, ParentElement as _, Styled as _, div,
    hsla,
};
use gpui_component::color_picker::ColorPickerState;
use gpui_component::slider::{Slider, SliderState};

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::settings_panel::controls::framed_slider;
use crate::window::controls::SMALL_TEXT_SIZE;

const TRACK_PARTS: u8 = 48;
const TRACK_HEIGHT: f32 = 10.0;
const ROW_HEIGHT: f32 = 32.0;
const LABEL_WIDTH: f32 = 64.0;
const VALUE_WIDTH: f32 = 36.0;
const GAP: f32 = 8.0;
const HALF: f32 = 0.5;
const WHOLE_CIRCLE: f32 = 360.0;
const WHOLE_PERCENTAGE: f32 = 100.0;

struct Component<'state> {
    label: &'static str,
    value: String,
    slider: &'state Entity<SliderState>,
    colour_at: fn(Hsla, f32) -> Hsla,
}

pub(super) fn colour_sliders(
    state: &Entity<ColorPickerState>,
    colours: &WindowColours,
    cx: &App,
) -> Div {
    let state = state.read(cx);
    let shown = state.value().unwrap_or_default();
    let sliders = state.sliders();
    let components = [
        Component {
            label: "Hue",
            value: format!("{:.0}°", shown.h * WHOLE_CIRCLE),
            slider: sliders.hue(),
            colour_at: |_, share| hsla(share, 1.0, HALF, 1.0),
        },
        Component {
            label: "Saturation",
            value: format!("{:.0}%", shown.s * WHOLE_PERCENTAGE),
            slider: sliders.saturation(),
            colour_at: |shown, share| hsla(shown.h, share, shown.l, 1.0),
        },
        Component {
            label: "Lightness",
            value: format!("{:.0}%", shown.l * WHOLE_PERCENTAGE),
            slider: sliders.lightness(),
            colour_at: |shown, share| hsla(shown.h, shown.s, share, 1.0),
        },
    ];
    let rows = components.map(|component| component.drawn(shown, colours));
    div().text_size(sized(SMALL_TEXT_SIZE)).children(rows)
}

impl Component<'_> {
    fn drawn(&self, shown: Hsla, colours: &WindowColours) -> AnyElement {
        let slider = Slider::new(self.slider)
            .accessibility_label(self.label)
            .w_full()
            .bg(gpui::transparent_black());
        let slider_on_track = div()
            .relative()
            .flex()
            .w_full()
            .items_center()
            .child(self.track(shown))
            .child(slider);
        let quiet = colours.quiet;
        div()
            .flex()
            .items_center()
            .gap(sized(GAP))
            .h(sized(ROW_HEIGHT))
            .child(
                div()
                    .flex_none()
                    .w(sized(LABEL_WIDTH))
                    .text_color(quiet)
                    .child(self.label),
            )
            .child(
                framed_slider(self.label, slider_on_track, colours)
                    .flex_1()
                    .mx_0(),
            )
            .child(
                div()
                    .flex_none()
                    .w(sized(VALUE_WIDTH))
                    .text_right()
                    .text_color(quiet)
                    .child(self.value.clone()),
            )
            .into_any_element()
    }

    fn track(&self, shown: Hsla) -> Div {
        let parts = (0..=TRACK_PARTS).map(|part| {
            let share = f32::from(part) / f32::from(TRACK_PARTS);
            div().flex_1().h_full().bg((self.colour_at)(shown, share))
        });
        div()
            .absolute()
            .left_0()
            .right_0()
            .flex()
            .h(sized(TRACK_HEIGHT))
            .rounded_full()
            .overflow_hidden()
            .children(parts)
    }
}
