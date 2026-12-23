use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext as _, Bounds, Context, Div, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement as _, ParentElement as _, Pixels, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, div, prelude::FluentBuilder as _,
};
use gpui_component::ElementExt as _;
use gpui_component::tooltip::Tooltip;
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::ColourPalette;

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::settings_view::ScopedColourChange;
use crate::settings_panel::controls::{explanation, wide_button};
use crate::settings_panel::resetting::{
    ResetLook, go_to_control_before, reset_button, space_for_reset,
};
use crate::window::controls::{SMALL_TEXT_SIZE, focus_outline, text_button};
use crate::window::in_window::InWindow;

use super::colour_picker::{ColourPicker, PickerClosed, PickerOpening};
use super::colour_place::ColourPlace;
use super::colour_swatches::{SwatchLook, swatch_button};
use super::colour_text::refusal_of;
use super::{ColoursShown, LookPage};

const GAP: f32 = 8.0;
const ROW_PADDING: f32 = 4.0;
const CORNER: f32 = 6.0;
const SWATCH_SIZE: f32 = 32.0;
const TEXT_TOP: f32 = 2.0;
const FIX_SIDE_PADDING: f32 = 6.0;
const FIX_HEIGHT: f32 = 20.0;
const FIX_EXPLAINED: &str = "Hard to read. Choose the nearest readable colour.";

pub(super) struct OpenPicker {
    picker: Entity<ColourPicker>,
    button: FocusHandle,
    button_place: Rc<Cell<Bounds<Pixels>>>,
    _closed: Subscription,
}

impl OpenPicker {
    fn is_for(&self, colour: ColourPlace, cx: &App) -> bool {
        self.picker.read(cx).is_for(colour)
    }
}

impl LookPage {
    fn switch_picker(&mut self, opening: PickerOpening, place: &mut InWindow<'_, '_, Self>) {
        let is_open = self
            .open_picker
            .as_ref()
            .is_some_and(|open| open.is_for(opening.colour, place.cx));
        if is_open {
            self.close_picker(place);
            return;
        }
        self.open_picker(opening, place);
    }

    fn open_picker(&mut self, opening: PickerOpening, place: &mut InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        let button_place = Rc::clone(&opening.button);
        let button = window.focused(cx).unwrap_or_else(|| cx.focus_handle());
        let application = self.application.clone();
        let picker = cx.new(|cx| ColourPicker::new(opening, &application, InWindow { window, cx }));
        let closed = cx.subscribe_in(&picker, window, |page, _, _: &PickerClosed, window, cx| {
            page.close_picker(&mut InWindow { window, cx });
        });
        window.focus(&picker.focus_handle(cx), cx);
        self.open_picker = Some(OpenPicker {
            picker,
            button,
            button_place,
            _closed: closed,
        });
        cx.notify();
    }

    fn close_picker(&mut self, place: &mut InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        if let Some(open) = self.open_picker.take() {
            window.focus(&open.button, cx);
        }
        cx.notify();
    }

    fn change_colour(&self, change: ScopedColourChange, cx: &mut Context<Self>) {
        self.application.update(cx, |application, cx| {
            application.change_colour(change, cx);
        });
    }
}

pub(super) struct ColourRows<'drawing, 'app> {
    pub page: &'drawing LookPage,
    pub colours: WindowColours,
    pub cx: &'drawing Context<'app, LookPage>,
}

impl ColourRows<'_, '_> {
    pub fn drawn(&self) -> Div {
        let scope = self.page.colours_shown.scope;
        let palette = scope.palette(self.page.application.read(self.cx));
        let rows = self
            .page
            .colours_shown
            .roles()
            .into_iter()
            .map(|role| self.row(role, &palette));
        div().children(rows).children(self.more_button())
    }

    fn more_button(&self) -> Option<AnyElement> {
        let shown = self.page.colours_shown;
        let all_roles = shown.section.all_roles().len();
        let has_more = all_roles > shown.section.common_roles().len();
        let label = match shown.has_all_roles {
            true => "Show the main ones".into(),
            false => format!("Show all {all_roles}"),
        };
        let button = wide_button("show-all-colours", label, &self.colours).on_click(
            self.page.shows_on_click(
                ColoursShown {
                    has_all_roles: !shown.has_all_roles,
                    ..shown
                },
                self.cx,
            ),
        );
        has_more.then(|| button.into_any_element())
    }

    fn place_of(&self, role: ColourRole) -> ColourPlace {
        ColourPlace {
            role,
            scope: self.page.colours_shown.scope,
        }
    }

    fn row(&self, role: ColourRole, palette: &ColourPalette) -> AnyElement {
        let is_picked = self.page.colours_shown.picked == Some(role);
        let text = self.page.colour_texts.get(&role);
        let refusal = text.and_then(|text| refusal_of(text.read(self.cx)));
        let name_and_value = div()
            .flex_1()
            .min_w_0()
            .child(div().truncate().child(role.label()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(sized(GAP))
                    .mt(sized(TEXT_TOP))
                    .children(text.cloned())
                    .child(self.contrast(role, palette)),
            )
            .children(refusal.map(|refusal| explanation(refusal, &self.colours).mb_0()));
        div()
            .id(SharedString::from(format!("colour-{role}")))
            .debug_selector(move || format!("colour-{role}"))
            .flex()
            .items_center()
            .gap(sized(GAP))
            .py(sized(ROW_PADDING))
            .pl(sized(ROW_PADDING))
            .rounded(sized(CORNER))
            .when(is_picked, |row| {
                row.anchor_scroll(Some(self.page.picked_row.clone()))
                    .shadow(focus_outline(&self.colours))
            })
            .when_some(text, |row, text| {
                row.on_prepaint(text.read(self.cx).notes_place())
            })
            .child(self.picker_button(role, palette))
            .child(name_and_value)
            .child(space_for_reset(self.reset_button_of(role)))
            .into_any_element()
    }

    fn picker_button(&self, role: ColourRole, palette: &ColourPalette) -> AnyElement {
        let colour = self.place_of(role);
        let open_picker = self
            .page
            .open_picker
            .as_ref()
            .filter(|open| open.is_for(colour, self.cx));
        let button_place =
            open_picker.map_or_else(Rc::default, |open| Rc::clone(&open.button_place));
        let noted_place = Rc::clone(&button_place);
        let look = SwatchLook {
            id: format!("choose-{role}"),
            label: format!("{} colour", role.label()),
            colours: &self.colours,
        };
        let button = swatch_button(palette.colour(role), look)
            .size(sized(SWATCH_SIZE))
            .aria_expanded(open_picker.is_some())
            .on_click(self.cx.listener(move |page, _, window, cx| {
                let opening = PickerOpening {
                    colour,
                    button: Rc::clone(&button_place),
                };
                page.switch_picker(opening, &mut InWindow { window, cx });
            }));
        div()
            .flex_none()
            .on_prepaint(move |bounds, _, _| noted_place.set(bounds))
            .child(button)
            .children(open_picker.map(|open| open.picker.clone()))
            .into_any_element()
    }

    fn contrast(&self, role: ColourRole, palette: &ColourPalette) -> AnyElement {
        let ratio = format!("{:.1}:1", palette.contrast_of(role));
        if palette.is_readable(role) {
            return div()
                .flex_none()
                .text_size(sized(SMALL_TEXT_SIZE))
                .text_color(self.colours.quiet)
                .child(ratio)
                .into_any_element();
        }
        let colour = self.place_of(role);
        let readable = palette.readable_colour_for(role);
        text_button(
            SharedString::from(format!("fix-{role}")),
            format!("{ratio} Fix"),
            &self.colours,
        )
        .aria_label(format!("Fix {}, contrast {ratio}", role.label()))
        .min_h(sized(FIX_HEIGHT))
        .px(sized(FIX_SIDE_PADDING))
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(self.colours.statuses.needs_you)
        .border_color(self.colours.statuses.needs_you)
        .tooltip(|window, cx| Tooltip::new(FIX_EXPLAINED).build(window, cx))
        .on_click(self.cx.listener(move |page, _, _, cx| {
            let change = colour.change_to(readable, page.application.read(cx));
            page.change_colour(change, cx);
        }))
        .into_any_element()
    }

    fn reset_button_of(&self, role: ColourRole) -> Option<AnyElement> {
        let colour = self.place_of(role);
        let application = self.page.application.read(self.cx);
        colour.own_colour(application)?;
        let without_change = colour.without_change(application).text();
        let look = ResetLook {
            id: format!("reset-{role}"),
            label: format!("Reset {} to {without_change}", role.label()),
        };
        let button = reset_button(look, &self.colours).on_click(self.cx.listener(
            move |page, event, window, cx| {
                let change = colour.change_back_to(None, page.application.read(cx));
                page.change_colour(change, cx);
                go_to_control_before(event, window, cx);
            },
        ));
        Some(button.into_any_element())
    }
}
