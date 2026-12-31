use gpui::{
    App, ClickEvent, ElementId, Hsla, InteractiveElement, IntoElement, ParentElement, Rems,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Svg, Window, div, text,
};
use gpui_component::tooltip::Tooltip;
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::ColourPalette;

use super::cell_colours::role_colour;
use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::window::click_look::{ClickLook, ReactsToClicks as _};

const BUTTON_SIDE: Rems = sized(24.0);
const ICON_SIDE: Rems = sized(14.0);
const CORNER: Rems = sized(4.0);
const FOCUS_OUTLINE: Rems = sized(2.0);
const SOLID: f32 = 1.0;

type ClickListener = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(Clone, Debug)]
pub struct ButtonText {
    pub name: SharedString,
    pub hint: SharedString,
}

#[derive(Clone, Copy, Debug)]
pub struct ButtonColours {
    icon: Hsla,
    window: WindowColours,
}

impl ButtonColours {
    pub fn new(icon: ColourRole, palette: &ColourPalette) -> Self {
        Self {
            icon: role_colour(palette, icon),
            window: WindowColours::new(palette, SOLID),
        }
    }
}

pub(super) fn readable_tooltip(hint: SharedString) -> Tooltip {
    Tooltip::element(move |_, _| text!(hint.clone()))
}

#[derive(IntoElement)]
pub struct ToolButton {
    icon: Svg,
    text: ButtonText,
    colours: ButtonColours,
    listener: Option<ClickListener>,
}

impl ToolButton {
    pub fn new(icon: Svg, text: ButtonText, colours: ButtonColours) -> Self {
        Self {
            icon,
            text,
            colours,
            listener: None,
        }
    }

    pub fn on_click(
        mut self,
        listener: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.listener = Some(Box::new(listener));
        self
    }
}

impl RenderOnce for ToolButton {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let ButtonText { name, hint } = self.text;
        let ButtonColours { icon, window } = self.colours;
        let selector = name.to_string();
        let button = div()
            .id(ElementId::from(name.clone()))
            .debug_selector(move || selector)
            .role(Role::Button)
            .aria_label(name)
            .tab_index(0)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(BUTTON_SIDE)
            .rounded(CORNER)
            .reacts_to_clicks(ClickLook::button_without_border(&window))
            .focus_visible(|style| style.border(FOCUS_OUTLINE).border_color(window.accent))
            .tooltip(move |window, cx| readable_tooltip(hint.clone()).build(window, cx))
            .child(self.icon.size(ICON_SIDE).text_color(icon));
        match self.listener {
            Some(listener) => button.on_click(listener),
            None => button,
        }
    }
}
