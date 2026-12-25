use gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement as _, KeyDownEvent,
    ParentElement as _, Role, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _,
};
use gpui_component::tooltip::Tooltip;
use omegaterm_engine::contract::colours::Colour;
use omegaterm_engine::contract::prompt::{PromptColour, PromptPart, PromptPartColour};
use omegaterm_engine::contract::settings::SettingChange;

use crate::app_zoom::sized;
use crate::settings_panel::look_page::colour_swatches::{
    SwatchLook, coloured_square, swatch_button,
};
use crate::settings_panel::setting_texts::{part_label, prompt_colour_text};
use crate::window::in_window::InWindow;

use super::PromptPage;
use super::part_rows::PartRows;

const BUTTON_SIZE: f32 = 20.0;
const HIDDEN_OPACITY: f32 = 0.4;
const SWATCH_HEIGHT: f32 = 24.0;
const SWATCH_GAP: f32 = 6.0;
const SPACE_BEFORE_SWATCHES: f32 = 28.0;
const SPACE_AROUND_SWATCHES: f32 = 4.0;

struct OfferedColour {
    part: PromptPart,
    colour: PromptColour,
    is_chosen: bool,
}

impl PromptPage {
    fn switch_colours(&mut self, part: PromptPart, cx: &mut Context<Self>) {
        let is_open = self.open_colours == Some(part);
        self.open_colours = (!is_open).then_some(part);
        cx.notify();
    }

    fn close_colours_on_escape(
        &mut self,
        event: &KeyDownEvent,
        place: &mut InWindow<'_, '_, Self>,
    ) {
        let InWindow { window, cx } = place;
        if event.keystroke.key != "escape" {
            return;
        }
        cx.stop_propagation();
        let part = self.open_colours.take();
        if let Some(focus) = part.and_then(|part| self.part_focus.get(&part)) {
            window.focus(&focus.colour, cx);
        }
        cx.notify();
    }
}

impl PartRows<'_, '_> {
    fn colour_of(&self, colour: PromptColour) -> Colour {
        let application = self.page.application.read(self.cx);
        application.appearance().palette().colour(colour.role())
    }

    fn colour_in_use(&self, part: PromptPart) -> Colour {
        let role = self.page.prompt(self.cx).role_of(part);
        let application = self.page.application.read(self.cx);
        application.appearance().palette().colour(role)
    }

    fn chosen_colour(&self, part: PromptPart) -> Option<PromptColour> {
        let own_choice = self.page.prompt(self.cx).colors.get(&part).copied();
        let in_use = self.colour_in_use(part);
        own_choice.or_else(|| {
            let mut offered = PromptColour::ALL.iter().copied();
            offered.find(|colour| self.colour_of(*colour) == in_use)
        })
    }

    pub(super) fn colour_button(&self, part: PromptPart) -> AnyElement {
        let is_hidden = !self.page.prompt(self.cx).shows(part);
        let colour = self.colour_in_use(part);
        if !self.is_usable {
            return coloured_square(colour, &self.colours)
                .flex_none()
                .size(sized(BUTTON_SIZE))
                .when(is_hidden, |square| square.opacity(HIDDEN_OPACITY))
                .into_any_element();
        }
        let look = SwatchLook {
            id: format!("colour-of-{part}"),
            label: format!("Colour of {}", part_label(part)),
            colours: &self.colours,
        };
        swatch_button(colour, look)
            .flex_none()
            .size(sized(BUTTON_SIZE))
            .when(is_hidden, |button| button.opacity(HIDDEN_OPACITY))
            .when_some(self.page.part_focus.get(&part), |button, focus| {
                button.track_focus(&focus.colour)
            })
            .aria_expanded(self.page.open_colours == Some(part))
            .on_click(
                self.cx
                    .listener(move |page, _, _, cx| page.switch_colours(part, cx)),
            )
            .into_any_element()
    }

    pub(super) fn colour_choice(&self, part: PromptPart) -> AnyElement {
        let chosen = self.chosen_colour(part);
        let swatches = PromptColour::ALL
            .iter()
            .map(|colour| OfferedColour {
                part,
                colour: *colour,
                is_chosen: chosen == Some(*colour),
            })
            .map(|offered| self.swatch(offered));
        div()
            .id("prompt-colours")
            .debug_selector(|| "prompt-colours".into())
            .role(Role::RadioGroup)
            .aria_label(format!("Colour of {}", part_label(part)))
            .on_key_down(self.cx.listener(|page, event, window: &mut Window, cx| {
                page.close_colours_on_escape(event, &mut InWindow { window, cx });
            }))
            .flex()
            .gap(sized(SWATCH_GAP))
            .pl(sized(SPACE_BEFORE_SWATCHES))
            .py(sized(SPACE_AROUND_SWATCHES))
            .children(swatches)
            .into_any_element()
    }

    fn swatch(&self, offered: OfferedColour) -> AnyElement {
        let OfferedColour {
            part,
            colour,
            is_chosen,
        } = offered;
        let name = prompt_colour_text(colour);
        let look = SwatchLook {
            id: format!("prompt-colour-{colour}"),
            label: name.into(),
            colours: &self.colours,
        };
        swatch_button(self.colour_of(colour), look)
            .flex_1()
            .h(sized(SWATCH_HEIGHT))
            .role(Role::RadioButton)
            .aria_selected(is_chosen)
            .when(is_chosen, |swatch| {
                swatch.border_2().border_color(self.colours.ink)
            })
            .tooltip(move |window, cx| Tooltip::new(name).build(window, cx))
            .on_click(self.cx.listener(move |page, _, _, cx| {
                let change = PromptPartColour {
                    part,
                    colour: Some(colour),
                };
                page.change(SettingChange::PromptPartColour(change), cx);
            }))
            .into_any_element()
    }
}
