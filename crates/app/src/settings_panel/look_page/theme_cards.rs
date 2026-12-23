use gpui::{
    AnyElement, App, Div, Entity, FontWeight, InteractiveElement as _, IntoElement as _,
    ParentElement as _, Role, SharedString, StatefulInteractiveElement as _, Styled as _, div,
};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::settings::{SettingsRequest, ThemeName};
use omegaterm_engine::settings::themes::palette_with_changes;

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::state::Application;
use crate::terminal_pane::cell_colours::role_colour;
use crate::window::click_look::{ClickLook, ReactsToClicks as _};
use crate::window::controls::{FocusOutline as _, SMALL_TEXT_SIZE};
use crate::window::revealing::ScrollsIntoView as _;

const COLUMNS: u16 = 2;
const GAP: f32 = 8.0;
const PADDING: f32 = 8.0;
const CORNER: f32 = 6.0;
const DOT_SIZE: f32 = 12.0;
const DOT_GAP: f32 = 4.0;
const CHOSEN_OUTLINE: f32 = 2.0;
const PREVIEW_ROLES: [ColourRole; 4] = [
    ColourRole::FishColorCommand,
    ColourRole::FishColorQuote,
    ColourRole::FishColorError,
    ColourRole::FishColorKeyword,
];

pub(super) fn theme_cards(
    application: &Entity<Application>,
    colours: &WindowColours,
    cx: &App,
) -> Div {
    let theme_in_use = application.read(cx).theme_in_use();
    let cards = ThemeName::ALL.iter().map(|theme| {
        let card = ThemeCard {
            theme: *theme,
            is_chosen: *theme == theme_in_use,
        };
        card.drawn(application, colours)
    });
    div()
        .grid()
        .grid_cols(COLUMNS)
        .gap(sized(GAP))
        .children(cards)
}

struct ThemeCard {
    theme: ThemeName,
    is_chosen: bool,
}

impl ThemeCard {
    fn drawn(&self, application: &Entity<Application>, colours: &WindowColours) -> AnyElement {
        let theme = self.theme;
        let palette = palette_with_changes(theme, []);
        let dots = PREVIEW_ROLES.map(|role| {
            div()
                .size(sized(DOT_SIZE))
                .rounded_full()
                .bg(role_colour(&palette, role))
        });
        let border = match self.is_chosen {
            true => colours.accent,
            false => colours.line,
        };
        let application = application.clone();
        div()
            .id(SharedString::from(format!("theme-{theme}")))
            .debug_selector(move || format!("theme-{theme}"))
            .focusable()
            .tab_stop(true)
            .role(Role::RadioButton)
            .aria_label(format!("{theme} theme"))
            .aria_selected(self.is_chosen)
            .p(sized(PADDING))
            .rounded(sized(CORNER))
            .border(sized(CHOSEN_OUTLINE))
            .border_color(border)
            .bg(role_colour(&palette, ColourRole::Background))
            .text_color(role_colour(&palette, ColourRole::Foreground))
            .text_size(sized(SMALL_TEXT_SIZE))
            .font_weight(FontWeight::MEDIUM)
            .reacts_to_clicks(ClickLook::picture(colours))
            .focus_outline(colours)
            .on_click(move |_, _, cx| {
                application
                    .read(cx)
                    .change_settings(SettingsRequest::ChooseTheme(theme));
            })
            .child(
                div()
                    .flex()
                    .gap(sized(DOT_GAP))
                    .mb(sized(DOT_GAP))
                    .children(dots),
            )
            .scrolls_into_view()
            .child(theme.name())
            .into_any_element()
    }
}
