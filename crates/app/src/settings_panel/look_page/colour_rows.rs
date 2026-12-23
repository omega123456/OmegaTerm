use gpui::{
    AnyElement, AppContext as _, Context, Div, Entity, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription,
    div, prelude::FluentBuilder as _,
};
use gpui_component::Sizable as _;
use gpui_component::color_picker::{ColorPicker, ColorPickerEvent, ColorPickerState};
use gpui_component::tooltip::Tooltip;
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::{Colour, ColourPalette};
use omegaterm_engine::contract::settings::ColourChange;

use crate::app_zoom::sized;
use crate::appearance::{WindowColours, exact_colour};
use crate::application::settings_view::ScopedColourChange;
use crate::icons::ControlIcon;
use crate::settings_panel::controls::wide_button;
use crate::terminal_pane::cell_colours::drawing_colour;
use crate::window::controls::{SMALL_TEXT_SIZE, ToolLook, focus_outline, text_button, tool_button};
use crate::window::in_window::InWindow;

use super::{ColoursShown, LookPage, shown_palette};

const GAP: f32 = 8.0;
const ROW_PADDING: f32 = 4.0;
const ROW_HEIGHT: f32 = 32.0;
const CORNER: f32 = 6.0;
const SPACE_FOR_RESET: f32 = 28.0;
const FIX_SIDE_PADDING: f32 = 6.0;
const FIX_HEIGHT: f32 = 20.0;
const FIX_EXPLAINED: &str = "Hard to read. Choose the nearest readable colour.";

pub(super) struct RolePicker {
    state: Entity<ColorPickerState>,
    shown: Option<Colour>,
    _choices: Subscription,
}

impl RolePicker {
    pub fn new(role: ColourRole, place: &mut InWindow<'_, '_, LookPage>) -> Self {
        let InWindow { window, cx } = place;
        let state = cx.new(|cx| ColorPickerState::new(window, cx));
        let choices = cx.subscribe(&state, move |page, _, event, cx| {
            let ColorPickerEvent::Change(chosen) = event;
            let colour = chosen.map(exact_colour);
            page.choose_colour(ColourChange { role, colour }, cx);
        });
        Self {
            state,
            shown: None,
            _choices: choices,
        }
    }

    pub fn show(&mut self, colour: Colour, place: &mut InWindow<'_, '_, LookPage>) {
        let InWindow { window, cx } = place;
        let is_being_changed = self.state.read(cx).is_open();
        if is_being_changed || self.shown == Some(colour) {
            return;
        }
        self.shown = Some(colour);
        self.state.update(*cx, |state, cx| {
            state.set_value(drawing_colour(colour), window, cx);
        });
    }
}

impl LookPage {
    fn choose_colour(&mut self, change: ColourChange, cx: &mut Context<Self>) {
        if let Some(picker) = self.pickers.get_mut(&change.role) {
            picker.shown = change.colour;
        }
        self.change_colour(change, cx);
    }

    fn change_colour(&self, change: ColourChange, cx: &mut Context<Self>) {
        let scope = self.colours_shown.scope;
        let before = scope.own_colours_for(change.role, self.application.read(cx));
        self.application.update(cx, |application, cx| {
            application.change_colour(ScopedColourChange { change, before }, cx);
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
        let palette = shown_palette(self.page.application.read(self.cx));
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

    fn row(&self, role: ColourRole, palette: &ColourPalette) -> AnyElement {
        let is_picked = self.page.colours_shown.picked == Some(role);
        let label = role.label();
        let picker = self.page.pickers.get(&role).map(|picker| {
            ColorPicker::new(&picker.state)
                .accessibility_label(format!("{label} colour"))
                .small()
        });
        div()
            .id(SharedString::from(format!("colour-{role}")))
            .debug_selector(move || format!("colour-{role}"))
            .flex()
            .items_center()
            .gap(sized(GAP))
            .min_h(sized(ROW_HEIGHT))
            .px(sized(ROW_PADDING))
            .rounded(sized(CORNER))
            .when(is_picked, |row| {
                row.anchor_scroll(Some(self.page.picked_row.clone()))
                    .shadow(focus_outline(&self.colours))
            })
            .children(picker)
            .child(div().flex_1().min_w_0().truncate().child(label))
            .child(self.contrast(role, palette))
            .child(
                div()
                    .flex_none()
                    .w(sized(SPACE_FOR_RESET))
                    .children(self.reset_button(role)),
            )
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
        let fixed = ColourChange {
            role,
            colour: Some(palette.readable_colour_for(role)),
        };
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
        .on_click(
            self.cx
                .listener(move |page, _, _, cx| page.change_colour(fixed, cx)),
        )
        .into_any_element()
    }

    fn reset_button(&self, role: ColourRole) -> Option<AnyElement> {
        let scope = self.page.colours_shown.scope;
        let is_changed = scope.has_change(role, self.page.application.read(self.cx));
        let look = ToolLook {
            id: SharedString::from(format!("reset-{role}")).into(),
            icon: ControlIcon::Close,
            label: format!("Reset {} to the theme's colour", role.label()).into(),
        };
        let reset = ColourChange { role, colour: None };
        let button = tool_button(look, &self.colours).on_click(
            self.cx
                .listener(move |page, _, _, cx| page.change_colour(reset, cx)),
        );
        is_changed.then(|| button.into_any_element())
    }
}
