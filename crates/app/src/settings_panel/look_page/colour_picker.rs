use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext as _, Bounds, Context, Div, Entity, EventEmitter, FocusHandle,
    Focusable, InteractiveElement as _, IntoElement, KeyDownEvent, MouseDownEvent,
    ParentElement as _, Pixels, Render, Role, ScrollHandle, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, anchored, deferred, div, px, size,
};
use gpui_component::color_picker::{ColorPickerEvent, ColorPickerState};
use omegaterm_engine::contract::colours::Colour;
use omegaterm_engine::contract::identifiers::TabId;

use crate::app_zoom::sized;
use crate::appearance::{WindowColours, exact_colour};
use crate::application::settings_view::ScopedColourChange;
use crate::application::state::Application;
use crate::settings_panel::controls::{Choice, SegmentedLook, explanation, segmented};
use crate::settings_panel::typed_field::{InUse, TypedField};
use crate::terminal_pane::cell_colours::drawing_colour;
use crate::window::controls::{SMALL_TEXT_SIZE, text_button};
use crate::window::in_window::InWindow;
use crate::window::revealing::RevealFocusedControl;

use super::colour_place::ColourPlace;
use super::colour_sliders::colour_sliders;
use super::colour_swatches::{ChosenSwatch, GridLook, SwatchGrid, coloured_square};
use super::colour_text::{ColourText, TextPlace, colour_text_in_use, refusal_of};

const WIDTH: f32 = 286.0;
const PADDING: f32 = 12.0;
const GAP: f32 = 8.0;
const CORNER: f32 = 8.0;
const SQUARE_SIZE: f32 = 28.0;
const LINE_HEIGHT: f32 = 28.0;
const DISTANCE_FROM_BUTTON: f32 = 4.0;
const MARGIN_IN_WINDOW: f32 = 8.0;
const BOTH_SIDES: f32 = 2.0;
const PICKER_LAYER: usize = 2;

pub(super) struct PickerClosed;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PickerPart {
    Swatches,
    Sliders,
}

struct ColourBefore {
    shown: Colour,
    own: Option<Colour>,
}

pub(super) struct ColourPicker {
    application: Entity<Application>,
    colour: ColourPlace,
    tab: Option<TabId>,
    before: ColourBefore,
    in_use: Colour,
    awaited: Option<Colour>,
    part: PickerPart,
    palette: SwatchGrid,
    state: Entity<ColorPickerState>,
    text: Entity<TypedField<ColourText>>,
    button: Rc<Cell<Bounds<Pixels>>>,
    scroll: ScrollHandle,
    _subscriptions: [Subscription; 2],
}

pub(super) struct PickerOpening {
    pub colour: ColourPlace,
    pub button: Rc<Cell<Bounds<Pixels>>>,
}

impl EventEmitter<PickerClosed> for ColourPicker {}

impl Focusable for ColourPicker {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.text.focus_handle(cx)
    }
}

impl ColourPicker {
    pub fn new(
        opening: PickerOpening,
        application: &Entity<Application>,
        place: InWindow<'_, '_, Self>,
    ) -> Self {
        let InWindow { window, cx } = place;
        let PickerOpening { colour, button } = opening;
        let running = application.read(cx);
        let in_use = colour.colour_in_use(running);
        let before = ColourBefore {
            shown: in_use,
            own: colour.own_colour(running),
        };
        let tab = running.workspace().active_tab().map(|tab| tab.id);
        let text_in_use = in_picker(colour, running);
        let state = cx.new(|cx| {
            let mut state = ColorPickerState::new(window, cx);
            state.set_value(drawing_colour(in_use), window, cx);
            state
        });
        let subscriptions = [
            cx.observe_in(application, window, |picker, _, window, cx| {
                picker.follow_application(InWindow { window, cx });
            }),
            cx.subscribe(&state, |picker, _, event, cx| {
                picker.follow_sliders(event, cx)
            }),
        ];
        Self {
            application: application.clone(),
            colour,
            tab,
            before,
            in_use,
            awaited: None,
            part: PickerPart::Swatches,
            palette: SwatchGrid::new(in_use, cx),
            state,
            text: TypedField::new(text_in_use, application, &mut InWindow { window, cx }),
            button,
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        }
    }

    pub fn is_for(&self, colour: ColourPlace) -> bool {
        self.colour == colour
    }

    fn follow_application(&mut self, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        let application = self.application.read(cx);
        if application.workspace().active_tab().map(|tab| tab.id) != self.tab {
            cx.emit(PickerClosed);
            return;
        }
        let text_in_use = in_picker(self.colour, application);
        let in_use = text_in_use.value;
        TypedField::follow(&self.text, text_in_use, &mut InWindow { window, cx });
        let is_an_older_choice = self.awaited.is_some_and(|awaited| awaited != in_use);
        if is_an_older_choice {
            return;
        }
        self.awaited = None;
        self.show(in_use, &mut InWindow { window, cx });
    }

    fn show(&mut self, colour: Colour, place: &mut InWindow<'_, '_, Self>) {
        if self.in_use == colour {
            return;
        }
        let InWindow { window, cx } = place;
        self.in_use = colour;
        self.state.update(*cx, |state, cx| {
            state.set_value(drawing_colour(colour), window, cx);
        });
        cx.notify();
    }

    pub fn choose_swatch(&mut self, chosen: ChosenSwatch, mut place: InWindow<'_, '_, Self>) {
        self.palette.reach_with_tab(chosen.place);
        self.show(chosen.colour, &mut place);
        self.choose(chosen.colour, place.cx);
    }

    pub fn move_in_palette(&mut self, event: &KeyDownEvent, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        if let Some(swatch) = self.palette.go_to_next(&event.keystroke.key) {
            window.focus(swatch, cx);
            cx.notify();
        }
    }

    fn choose(&mut self, colour: Colour, cx: &mut Context<Self>) {
        self.in_use = colour;
        self.awaited = Some(colour);
        let change = self.colour.change_to(colour, self.application.read(cx));
        self.make(change, cx);
    }

    fn follow_sliders(&mut self, event: &ColorPickerEvent, cx: &mut Context<Self>) {
        let ColorPickerEvent::Change(chosen) = event;
        if let Some(chosen) = chosen {
            self.choose(exact_colour(*chosen), cx);
        }
    }

    fn show_part(&mut self, part: PickerPart, cx: &mut Context<Self>) {
        self.part = part;
        cx.notify();
    }

    fn go_back(&mut self, place: &mut InWindow<'_, '_, Self>) {
        let colour = self.before.shown;
        self.show(colour, place);
        self.awaited = Some(colour);
        let application = self.application.read(place.cx);
        let change = self.colour.change_back_to(self.before.own, application);
        self.make(change, place.cx);
    }

    fn make(&self, change: ScopedColourChange, cx: &mut Context<Self>) {
        self.application.update(cx, |application, cx| {
            application.change_colour(change, cx);
        });
        cx.notify();
    }

    fn close_on_escape(event: &KeyDownEvent, cx: &mut Context<Self>) {
        if event.keystroke.key == "escape" {
            cx.stop_propagation();
            cx.emit(PickerClosed);
        }
    }

    fn close_on_press_outside(&self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        if !self.button.get().contains(&event.position) {
            cx.emit(PickerClosed);
        }
    }

    fn colour_line(&self, colours: &WindowColours, cx: &App) -> AnyElement {
        let refusal = refusal_of(self.text.read(cx));
        let name = div()
            .flex_1()
            .min_w_0()
            .truncate()
            .child(self.colour.role.label());
        div()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(sized(GAP))
                    .child(square(self.in_use, colours))
                    .child(self.text.clone())
                    .child(name),
            )
            .children(refusal.map(|refusal| explanation(refusal, colours).mt(sized(GAP)).mb_0()))
            .into_any_element()
    }

    fn line_before(&self, colours: &WindowColours, cx: &Context<Self>) -> AnyElement {
        let before = self.before.shown;
        let is_changed = self.in_use != before;
        let go_back = text_button("back-to-colour-before", "Go back", colours)
            .aria_label(format!("Go back to {before}"))
            .on_click(cx.listener(|picker, _, window, cx| {
                picker.go_back(&mut InWindow { window, cx });
            }));
        div()
            .flex()
            .items_center()
            .gap(sized(GAP))
            .min_h(sized(LINE_HEIGHT))
            .text_size(sized(SMALL_TEXT_SIZE))
            .child(square(before, colours))
            .child(div().flex_1().child(format!("Before: {before}")))
            .children(is_changed.then_some(go_back))
            .into_any_element()
    }

    fn parts(&self, colours: &WindowColours, cx: &Context<Self>) -> AnyElement {
        let look = SegmentedLook {
            name: "Choose with",
            colours,
        };
        let choices = [
            (PickerPart::Swatches, "Palette"),
            (PickerPart::Sliders, "Sliders"),
        ]
        .map(|(value, label)| Choice {
            label,
            is_chosen: value == self.part,
            value,
        });
        segmented(&look, choices, |part| {
            cx.listener(move |picker, _, _, cx| picker.show_part(part, cx))
        })
        .mb_0()
        .into_any_element()
    }

    fn shown_part(&self, colours: &WindowColours, cx: &Context<Self>) -> AnyElement {
        match self.part {
            PickerPart::Sliders => colour_sliders(&self.state, colours, cx).into_any_element(),
            PickerPart::Swatches => self.palette.drawn(&GridLook {
                chosen: self.in_use,
                colours,
                cx,
            }),
        }
    }
}

fn square(colour: Colour, colours: &WindowColours) -> Div {
    coloured_square(colour, colours)
        .flex_none()
        .size(sized(SQUARE_SIZE))
}

fn in_picker(colour: ColourPlace, application: &Application) -> InUse<ColourText> {
    let in_use = colour_text_in_use(colour, application);
    InUse {
        setting: ColourText {
            shown_in: TextPlace::Picker,
            ..in_use.setting
        },
        ..in_use
    }
}

impl Render for ColourPicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colours = *self.application.read(cx).appearance().colours();
        let margins = px(MARGIN_IN_WINDOW * BOTH_SIDES);
        let room = window.viewport_size() - size(margins, margins);
        let label = format!("{} colour", self.colour.role.label());
        let scroll = self.scroll.clone();
        let content = div()
            .id("colour-picker")
            .debug_selector(|| "colour-picker".into())
            .role(Role::Dialog)
            .aria_label(label)
            .occlude()
            .tab_group()
            .on_key_down(cx.listener(|_, event, _, cx| Self::close_on_escape(event, cx)))
            .on_mouse_down_out(
                cx.listener(|picker, event, _, cx| picker.close_on_press_outside(event, cx)),
            )
            .on_action(move |request: &RevealFocusedControl, window, _| {
                request.scroll(&scroll, window);
            })
            .track_scroll(&self.scroll)
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(sized(GAP))
            .w(sized(WIDTH))
            .max_w(room.width)
            .max_h(room.height)
            .p(sized(PADDING))
            .rounded(sized(CORNER))
            .border_1()
            .border_color(colours.line)
            .bg(colours.raised)
            .text_color(colours.ink)
            .shadow_lg()
            .child(self.colour_line(&colours, cx))
            .child(self.line_before(&colours, cx))
            .child(self.parts(&colours, cx))
            .child(self.shown_part(&colours, cx));
        deferred(
            anchored()
                .snap_to_window_with_margin(px(MARGIN_IN_WINDOW))
                .child(div().pt(sized(DISTANCE_FROM_BUTTON)).child(content)),
        )
        .with_priority(PICKER_LAYER)
    }
}
