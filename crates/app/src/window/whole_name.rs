use gpui::{
    AnyElement, App, Bounds, Canvas, Div, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, Rems, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, StyledText,
    TextLayout, Window, canvas, div, rems,
};
use gpui_component::tooltip::Tooltip;

use super::text_width::LetterLook;

const NAME_TEXT_SIZE: Rems = rems(0.875);

pub struct NamePlace {
    pub name: SharedString,
    pub room: Pixels,
}

impl NamePlace {
    pub fn cuts_the_name(&self, window: &Window) -> bool {
        natural_width(&self.name, window) > self.room
    }

    pub fn filled_with(self, drawn_name: impl IntoElement, window: &Window) -> AnyElement {
        let is_cut = self.cuts_the_name(window);
        let selector = format!("name: {}", self.name);
        let place = div()
            .id(self.name.clone())
            .debug_selector(move || selector)
            .min_w_0()
            .max_w(self.room)
            .truncate()
            .child(drawn_name);
        if !is_cut {
            return place.into_any_element();
        }
        with_tooltip(place, self.name).into_any_element()
    }
}

pub fn name_told_whole_when_cut(name: impl Into<SharedString>) -> Div {
    let name = name.into();
    let text = StyledText::new(name.clone());
    let drawn_name = DrawnName {
        layout: text.layout().clone(),
        name,
    };
    div()
        .relative()
        .truncate()
        .child(text)
        .child(drawn_name.tooltip_when_cut().absolute().inset_0())
}

struct DrawnName {
    name: SharedString,
    layout: TextLayout,
}

impl DrawnName {
    fn tooltip_when_cut(self) -> Canvas<Option<AnyElement>> {
        canvas(
            move |bounds, window, cx| self.layer_when_cut(LayerPlace { bounds, window, cx }),
            |_, layer, window, cx| paint_layer(layer, window, cx),
        )
    }

    fn layer_when_cut(self, place: LayerPlace<'_>) -> Option<AnyElement> {
        let is_cut = self.layout.text() != self.name;
        is_cut.then(|| place.layer_that_tells(self.name))
    }
}

struct LayerPlace<'drawing> {
    bounds: Bounds<Pixels>,
    window: &'drawing mut Window,
    cx: &'drawing mut App,
}

impl LayerPlace<'_> {
    fn layer_that_tells(self, whole_name: SharedString) -> AnyElement {
        let Self { bounds, window, cx } = self;
        let selector = format!("whole name: {whole_name}");
        let layer = div()
            .id("whole-name")
            .debug_selector(move || selector)
            .size_full();
        let mut layer = with_tooltip(layer, whole_name).into_any_element();
        layer.prepaint_as_root(bounds.origin, bounds.size.into(), window, cx);
        layer
    }
}

fn paint_layer(layer: Option<AnyElement>, window: &mut Window, cx: &mut App) {
    if let Some(mut layer) = layer {
        layer.paint(window, cx);
    }
}

pub fn with_tooltip(place: Stateful<Div>, text: impl Into<SharedString>) -> Stateful<Div> {
    let text = text.into();
    place.tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx))
}

pub fn natural_width(name: &str, window: &Window) -> Pixels {
    let letters = LetterLook {
        size: NAME_TEXT_SIZE,
        weight: window.text_style().font_weight,
    };
    letters.width_of(name, window)
}
