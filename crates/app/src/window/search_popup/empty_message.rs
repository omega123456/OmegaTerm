use gpui::{
    Div, FontWeight, InteractiveElement as _, ParentElement as _, Role, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, div,
};

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::window::controls::SMALL_TEXT_SIZE;

const TITLE_GAP: f32 = 4.0;

pub struct EmptyPadding {
    pub side: f32,
    pub top: f32,
}

pub struct EmptyMessage {
    pub id: &'static str,
    pub title: SharedString,
    pub note: SharedString,
    pub padding: EmptyPadding,
}

impl EmptyMessage {
    pub fn drawn(self, colours: &WindowColours) -> Stateful<Div> {
        div()
            .id(self.id)
            .role(Role::Status)
            .aria_label(self.title.clone())
            .flex()
            .flex_col()
            .items_center()
            .px(sized(self.padding.side))
            .py(sized(self.padding.top))
            .text_center()
            .text_size(sized(SMALL_TEXT_SIZE))
            .text_color(colours.quiet)
            .child(
                div()
                    .mb(sized(TITLE_GAP))
                    .text_color(colours.ink)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.title),
            )
            .child(self.note)
    }
}
