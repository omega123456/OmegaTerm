use gpui::{
    AnyElement, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Rems,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, rems,
};
use gpui_component::tooltip::Tooltip;

const NAME_TEXT_SIZE: Rems = rems(0.875);

pub struct NamePlace {
    pub name: SharedString,
    pub room: Pixels,
}

impl NamePlace {
    pub fn cuts_the_name(&self, window: &Window) -> bool {
        natural_width(&self.name, window) > self.room
    }

    pub fn filled_with(self, drawn_name: impl IntoElement, window: &Window) -> AnyElement {
        let is_cut = self.cuts_the_name(window);
        let selector = format!("name: {}", self.name);
        let place = div()
            .id(self.name.clone())
            .debug_selector(move || selector)
            .min_w_0()
            .max_w(self.room)
            .truncate()
            .child(drawn_name);
        if !is_cut {
            return place.into_any_element();
        }
        let whole_name = self.name;
        place
            .tooltip(move |window, cx| Tooltip::new(whole_name.clone()).build(window, cx))
            .into_any_element()
    }
}

pub fn natural_width(name: &str, window: &Window) -> Pixels {
    let size = NAME_TEXT_SIZE.to_pixels(window.rem_size());
    let run = window.text_style().to_run(name.len());
    window
        .text_system()
        .layout_line(name, size, &[run], None)
        .width
}
