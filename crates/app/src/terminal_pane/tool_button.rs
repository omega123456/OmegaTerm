use gpui::{
    App, ClickEvent, ElementId, Hsla, InteractiveElement, IntoElement, ParentElement, Pixels,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Svg, Window, div, px,
};
use gpui_component::tooltip::Tooltip;

const BUTTON_SIDE: Pixels = px(24.0);
const ICON_SIDE: Pixels = px(14.0);
const CORNER: Pixels = px(4.0);
const POINTED_AT_OPACITY: f32 = 0.07;

type ClickListener = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(Clone, Debug)]
pub struct ButtonText {
    pub name: SharedString,
    pub hint: SharedString,
}

#[derive(IntoElement)]
pub struct ToolButton {
    icon: Svg,
    text: ButtonText,
    colour: Hsla,
    listener: Option<ClickListener>,
}

impl ToolButton {
    pub fn new(icon: Svg, text: ButtonText, colour: Hsla) -> Self {
        Self {
            icon,
            text,
            colour,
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
        let colour = self.colour;
        let button = div()
            .id(ElementId::from(name.clone()))
            .role(Role::Button)
            .aria_label(name)
            .tab_index(0)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(BUTTON_SIDE)
            .rounded(CORNER)
            .cursor_pointer()
            .hover(|style| style.bg(colour.opacity(POINTED_AT_OPACITY)))
            .focus_visible(|style| style.bg(colour.opacity(POINTED_AT_OPACITY)))
            .tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx))
            .child(self.icon.size(ICON_SIDE).text_color(colour));
        match self.listener {
            Some(listener) => button.on_click(listener),
            None => button,
        }
    }
}
