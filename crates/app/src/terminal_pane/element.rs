use gpui::{
    App, Bounds, DispatchPhase, Element, ElementId, Entity, Focusable as _, GlobalElementId,
    Hitbox, HitboxBehavior, InspectorElementId, LayoutId, MouseDownEvent, MouseExitEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, ScrollEvent, Style, Window, relative,
};

use crate::window::in_window::InWindow;

use super::pane::TerminalPane;
use super::prepared_pane::PreparedPane;
use super::text_input::PaneTextInput;

pub struct TerminalElement {
    pub pane: Entity<TerminalPane>,
}

impl Element for TerminalElement {
    type RequestLayoutState = ();
    type PrepaintState = PreparedPane;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        style.size.height = relative(1.0).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        self.pane.update(cx, |pane, cx| {
            prepare_pane(pane, hitbox, InWindow { window, cx })
        })
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepared: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        prepared.paint(window, cx);
        let focus = self.pane.read(cx).focus_handle(cx);
        let text_input = PaneTextInput {
            pane: self.pane.clone(),
        };
        window.handle_input(&focus, text_input, cx);
        listen_to_pointer(&self.pane, &prepared.hitbox, window);
    }
}

fn prepare_pane(
    pane: &mut TerminalPane,
    hitbox: Hitbox,
    place: InWindow<'_, '_, TerminalPane>,
) -> PreparedPane {
    let was_showing = pane.shows_scroll_to_bottom();
    let prepared = pane.prepare_drawing(hitbox, place.window);
    if pane.shows_scroll_to_bottom() != was_showing {
        let entity = place.cx.entity();
        place
            .cx
            .defer(move |cx| entity.update(cx, |_, cx| cx.notify()));
    }
    prepared
}

fn listen_to_pointer(pane: &Entity<TerminalPane>, area: &Hitbox, window: &mut Window) {
    let listener = pane.clone();
    let hitbox = area.clone();
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble && hitbox.is_hovered(window) {
            listener.update(cx, |pane, cx| pane.press_pointer(event, cx));
        }
    });

    let listener = pane.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _window, cx| {
        if phase == DispatchPhase::Bubble {
            listener.update(cx, |pane, cx| pane.release_pointer(event, cx));
        }
    });

    let listener = pane.clone();
    let hitbox = area.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        let is_over_pane = hitbox.is_hovered(window);
        if phase == DispatchPhase::Bubble {
            listener.update(cx, |pane, cx| pane.note_pointer(is_over_pane, cx));
            listener.update(cx, |pane, cx| pane.move_pointer(event, cx));
        }
    });

    let listener = pane.clone();
    window.on_mouse_event(move |_: &MouseExitEvent, phase, _window, cx| {
        if phase == DispatchPhase::Bubble {
            listener.update(cx, |pane, cx| pane.note_pointer(false, cx));
        }
    });

    let listener = pane.clone();
    let hitbox = area.clone();
    window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
        if phase == DispatchPhase::Capture && hitbox.should_handle_scroll(window) {
            listener.update(cx, |pane, cx| pane.turn_wheel(event, cx));
        }
    });
}
