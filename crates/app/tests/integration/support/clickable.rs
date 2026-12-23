use std::collections::HashSet;

use gpui::{
    Bounds, CursorStyle, Modifiers, MouseButton, Pixels, Point, ScaledPixels, VisualTestContext,
    point, px,
};

use super::pointer_style::shown_pointer_style;
use super::window_tester::AccessibleElement;

const BESIDE_EVERYTHING: Point<Pixels> = point(px(1.0), px(1.0));
const SHAPES_FOR_CLICKING: [CursorStyle; 1] = [CursorStyle::PointingHand];
const SHAPES_FOR_DRAGGING: [CursorStyle; 2] = [CursorStyle::ResizeColumn, CursorStyle::ResizeRow];

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct Clickable {
    role: String,
    selector: String,
}

#[derive(Debug, PartialEq)]
struct ShownQuad {
    bounds: Bounds<ScaledPixels>,
    colours: String,
}

impl Clickable {
    pub fn all_in_window(cx: &mut VisualTestContext) -> Vec<Self> {
        AccessibleElement::all_in_window(cx)
            .iter()
            .filter(|element| element.can_be_clicked() || element.role() == "Slider")
            .map(Self::new)
            .collect()
    }

    pub fn added_by(
        cx: &mut VisualTestContext,
        open: impl FnOnce(&mut VisualTestContext),
    ) -> Vec<Self> {
        let before: HashSet<Self> = Self::all_in_window(cx).into_iter().collect();
        open(cx);
        cx.run_until_parked();
        Self::all_in_window(cx)
            .into_iter()
            .filter(|clickable| !before.contains(clickable))
            .collect()
    }

    fn new(element: &AccessibleElement) -> Self {
        let label = element.label();
        let selector = match element.role() {
            "MenuItem" => format!("menu item: {label}"),
            "ListItem" => format!("choice: {label}"),
            "Slider" => format!("slider: {label}"),
            "ComboBox" => label.to_owned(),
            _ => selector_of_id(element.id()),
        };
        Self {
            role: element.role().to_owned(),
            selector,
        }
    }

    pub fn selector(&self) -> &str {
        &self.selector
    }

    fn problem(&self, cx: &mut VisualTestContext) -> Option<String> {
        cx.simulate_mouse_move(BESIDE_EVERYTHING, None, Modifiers::default());
        cx.run_until_parked();
        let Some(place) = place_of(&self.selector, cx) else {
            return Some(format!("{self:?} has no selector that is its id"));
        };
        let resting = quads_in(place, cx);
        cx.simulate_mouse_move(place.center(), None, Modifiers::default());
        cx.run_until_parked();
        let pointer = shown_pointer_style(cx);
        let pointed_at = quads_in(place, cx);
        cx.simulate_mouse_down(place.center(), MouseButton::Left, Modifiers::default());
        let pressed = quads_in(place, cx);
        cx.simulate_mouse_up(BESIDE_EVERYTHING, MouseButton::Left, Modifiers::default());
        cx.run_until_parked();

        if !self.fitting_pointers().contains(&pointer) {
            return Some(format!("{self:?} has the pointer {pointer:?}"));
        }
        if pointed_at == resting {
            return Some(format!("{self:?} does not change when it is pointed at"));
        }
        if pressed == pointed_at || pressed == resting {
            return Some(format!("{self:?} does not change when it is pressed"));
        }
        None
    }

    fn fitting_pointers(&self) -> &'static [CursorStyle] {
        match self.role.as_str() {
            "Splitter" => &SHAPES_FOR_DRAGGING,
            _ => &SHAPES_FOR_CLICKING,
        }
    }
}

pub fn assert_all_show_that_they_can_be_clicked(
    clickables: &[Clickable],
    cx: &mut VisualTestContext,
) {
    assert!(!clickables.is_empty());
    let problems: Vec<String> = clickables
        .iter()
        .filter_map(|clickable| clickable.problem(cx))
        .collect();
    assert!(problems.is_empty(), "{problems:#?}");
}

pub fn assert_does_not_react(selector: &str, cx: &mut VisualTestContext) {
    cx.simulate_mouse_move(BESIDE_EVERYTHING, None, Modifiers::default());
    cx.run_until_parked();
    let place = place_of(selector, cx).unwrap();
    let resting = quads_in(place, cx);

    cx.simulate_mouse_move(place.center(), None, Modifiers::default());
    cx.run_until_parked();

    assert_eq!(shown_pointer_style(cx), CursorStyle::Arrow, "{selector}");
    assert_eq!(quads_in(place, cx), resting, "{selector}");
}

fn selector_of_id(id: &str) -> String {
    let inside = |kind: &str| {
        id.strip_prefix(kind)
            .and_then(|rest| rest.strip_suffix(')'))
            .map(|inside| inside.replace('"', ""))
    };
    inside("Name(")
        .or_else(|| inside("NamedInteger(").map(|name| name.replace(", ", "-")))
        .unwrap_or_else(|| id.to_owned())
}

fn place_of(selector: &str, cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    cx.debug_bounds(selector.to_owned().leak())
}

fn quads_in(place: Bounds<Pixels>, cx: &mut VisualTestContext) -> Vec<ShownQuad> {
    cx.update(|window, _| {
        let place = place.scale(window.scale_factor());
        window
            .painted_quads()
            .into_iter()
            .filter(|quad| quad.bounds.intersects(&place))
            .map(|quad| ShownQuad {
                bounds: quad.bounds,
                colours: format!("{:?} {:?}", quad.background, quad.border_color),
            })
            .collect()
    })
}
