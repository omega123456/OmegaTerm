use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, Context, Div, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Stateful, StatefulInteractiveElement as _, Styled as _, Window,
    div, point, px,
};
use gpui_component::scroll::ScrollableElement as _;

use crate::app_zoom::sized;
use crate::application::state::Application;
use crate::window::in_window::InWindow;
use crate::window::revealing::RevealFocusedControl;
use crate::window::search_popup::{
    CloseAction, FilterChip, PopupFrame, ROWS_PADDING, SearchBar, filter_chips, is_short_window,
};

use super::CommandPalette;
use super::choice::Choice;
use super::filter::PaletteFilter;
use super::footer::{Footer, footer_without_rows};
use super::list::PaletteList;
use super::preview::{preview_box, preview_for};
use super::row_view::{RowDrawing, RowPlace};
use super::rows::RowContent;
use super::sections::Section;
use super::view::{
    LIST_MAX_HEIGHT, NAMES, PLACE, PaletteStyle, SEARCH_LABEL, close_keycap, group_header,
    notice_line, vacancy_message,
};

struct NumberedSection<'section> {
    section: &'section Section,
    first_row: usize,
}

impl CommandPalette {
    fn close_action(&self) -> CloseAction {
        let application = self.application.clone();
        Rc::new(move |cx| application.update(cx, Application::close_list))
    }

    pub(super) fn drawing<'drawing>(
        &self,
        style: &'drawing PaletteStyle,
        cx: &'drawing Context<Self>,
    ) -> RowDrawing<'drawing> {
        let application = self.application.read(cx);
        RowDrawing {
            application,
            source_pane: application.pane_below_the_palette(),
            style,
        }
    }

    fn content(&self, window: &Window, cx: &Context<Self>) -> Vec<AnyElement> {
        let Some(list) = &self.list else {
            return Vec::new();
        };
        let style = PaletteStyle::of(self.application.read(cx));
        let colours = &style.colours;
        let search_bar = SearchBar {
            input: &self.search,
            label: SEARCH_LABEL,
            close_button: close_keycap(self.close_action(), colours).into_any_element(),
        };
        let chips = filter_chips(self.chips(list, cx), colours);
        let preview = (!is_short_window(window))
            .then(|| self.preview(&style, cx))
            .flatten();
        [
            search_bar.drawn(colours).into_any_element(),
            chips.into_any_element(),
            self.rows_area(list, cx),
        ]
        .into_iter()
        .chain(preview)
        .chain([self.footer(cx), self.announcement.drawn()])
        .collect()
    }

    fn chips(&self, list: &PaletteList, cx: &Context<Self>) -> Vec<Stateful<Div>> {
        let colours = self.application.read(cx).appearance().colours();
        PaletteFilter::ALL
            .into_iter()
            .map(|filter| {
                let chip = FilterChip {
                    id: filter.id(),
                    label: filter.label(),
                    count: list.counts().shown_with(filter),
                    is_active: list.filter() == filter,
                    is_urgent: false,
                };
                chip.drawn(colours)
                    .on_click(Self::chooses_filter(filter, cx))
            })
            .collect()
    }

    fn chooses_filter(
        filter: PaletteFilter,
        cx: &Context<Self>,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        cx.listener(move |palette, _: &ClickEvent, window, cx| {
            palette.choose_filter(filter, cx);
            palette.type_in_the_search(InWindow { window, cx });
        })
    }

    fn clicks_row(
        index: usize,
        cx: &Context<Self>,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        cx.listener(move |palette, _: &ClickEvent, window, cx| {
            palette.click_row(index, InWindow { window, cx });
        })
    }

    fn makes_choice(
        choice: Choice,
        cx: &Context<Self>,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        cx.listener(move |palette, _: &ClickEvent, window, cx| {
            palette.choose(choice, InWindow { window, cx });
        })
    }

    fn rows_area(&self, list: &PaletteList, cx: &Context<Self>) -> AnyElement {
        let area = self.scroll.clone();
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .max_h(sized(LIST_MAX_HEIGHT))
            .on_action(move |request: &RevealFocusedControl, window, _| {
                request.scroll(&area, window);
            })
            .child(
                div()
                    .id("command-palette-rows")
                    .debug_selector(|| "command-palette-rows".into())
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .p(sized(ROWS_PADDING))
                    .children(self.items(list, cx)),
            )
            .vertical_scrollbar(&self.scroll)
            .into_any_element()
    }

    fn items(&self, list: &PaletteList, cx: &Context<Self>) -> Vec<AnyElement> {
        if let Some(vacancy) = list.vacancy() {
            let colours = self.application.read(cx).appearance().colours();
            return vec![vacancy_message(vacancy, colours)];
        }
        let mut items = Vec::new();
        let mut first_row = 0;
        for section in list.sections() {
            items.extend(self.items_of(NumberedSection { section, first_row }, cx));
            first_row += section.rows.len();
        }
        items
    }

    fn items_of(&self, numbered: NumberedSection<'_>, cx: &Context<Self>) -> Vec<AnyElement> {
        let NumberedSection { section, first_row } = numbered;
        let style = PaletteStyle::of(self.application.read(cx));
        let colours = &style.colours;
        let heading = section
            .heading
            .as_ref()
            .map(|heading| group_header(heading, colours));
        let notices = section
            .notices
            .iter()
            .map(|notice| notice_line(notice, colours));
        let drawing = self.drawing(&style, cx);
        let rows = section.rows.iter().enumerate().map(|(offset, row)| {
            let place = self.place_of(first_row + offset);
            drawing
                .drawn(&row.content, &place)
                .on_click(Self::clicks_row(place.index, cx))
                .into_any_element()
        });
        heading.into_iter().chain(notices).chain(rows).collect()
    }

    fn place_of(&self, index: usize) -> RowPlace {
        let selected = self.list.as_ref().map(PaletteList::selected_index);
        RowPlace {
            index,
            is_selected: selected == Some(index),
        }
    }

    fn preview(&self, style: &PaletteStyle, cx: &Context<Self>) -> Option<AnyElement> {
        let Some(RowContent::ProjectCommand(command)) = self.selected_content() else {
            return None;
        };
        let preview = preview_for(command, self.application.read(cx))?;
        Some(preview_box(&preview, style))
    }

    fn footer(&self, cx: &Context<Self>) -> AnyElement {
        let application = self.application.read(cx);
        let Some(content) = self.selected_content() else {
            let has_text = !self.search.read(cx).value().is_empty();
            return footer_without_rows(application, has_text);
        };
        Footer::of(content, application).drawn(application, |button, choice| {
            button.on_click(Self::makes_choice(choice, cx))
        })
    }

    fn reveal_selected_row(&mut self) {
        if !std::mem::take(&mut self.reveals_selection) {
            return;
        }
        let Some(list) = &self.list else {
            return;
        };
        let position = list.selected_scroll_position();
        if position == 0 {
            self.scroll.set_offset(point(px(0.0), px(0.0)));
            return;
        }
        self.scroll.scroll_to_item(position);
    }
}

impl Render for CommandPalette {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.reveal_selected_row();
        let frame = PopupFrame {
            names: NAMES,
            place: PLACE,
            focus: self.focus.clone(),
            close: self.close_action(),
            colours: *self.application.read(cx).appearance().colours(),
        };
        let parts = self.content(window, cx);
        frame.around(parts, window)
    }
}
