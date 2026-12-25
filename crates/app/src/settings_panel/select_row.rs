use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext as _, Context, Div, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, prelude::FluentBuilder as _, px,
};
use gpui_component::label::Label;
use gpui_component::searchable_list::SearchableListItem;
use gpui_component::select::{Select, SelectEvent, SelectState};
use gpui_component::tooltip::Tooltip;
use gpui_component::{ElementExt as _, Sizable as _};

use crate::app_zoom::{drawn_length, sized};
use crate::appearance::WindowColours;
use crate::window::click_look::{ClickLook, ReactsToClicks as _};
use crate::window::controls::layer_that_shows_clicks;
use crate::window::in_window::InWindow;
use crate::window::whole_name::{NamePlace, natural_width};

const CORNER: f32 = 6.0;
const ROW_BOTTOM: f32 = 8.0;
const SPACE_BESIDE_A_NAME: f32 = 48.0;
const MARGIN_IN_WINDOW: f32 = 8.0;
const BOTH_SIDES: f32 = 2.0;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct SelectItem<Value> {
    pub value: Value,
    pub title: SharedString,
}

impl<Value: Clone + PartialEq + 'static> SearchableListItem for SelectItem<Value> {
    type Value = Value;

    fn title(&self) -> SharedString {
        self.title.clone()
    }

    fn value(&self) -> &Self::Value {
        &self.value
    }

    fn render(&self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let name = self.place_in_list(window).filled_with(self.title(), window);
        choice_in_list(self.title(), name, cx)
    }

    fn render_highlighted(
        &self,
        query: &str,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let highlighted = Label::new(self.title()).highlights(query.to_owned());
        let name = self.place_in_list(window).filled_with(highlighted, window);
        choice_in_list(self.title(), name, cx)
    }
}

fn choice_in_list(title: SharedString, name: AnyElement, cx: &App) -> Div {
    let look = ClickLook::button_without_border(cx.global::<WindowColours>());
    div()
        .relative()
        .w_full()
        .min_w_0()
        .child(layer_that_shows_clicks(format!("choice: {title}"), look))
        .child(name)
}

impl<Value> SelectItem<Value> {
    fn place_in_list(&self, window: &Window) -> NamePlace {
        NamePlace {
            name: self.title.clone(),
            room: widest_list(window) - drawn_length(SPACE_BESIDE_A_NAME, window),
        }
    }
}

fn widest_list(window: &Window) -> Pixels {
    window.viewport_size().width - px(MARGIN_IN_WINDOW * BOTH_SIDES)
}

#[derive(Clone, PartialEq)]
pub(super) struct SelectContent<Value> {
    pub offers_search: bool,
    pub label: &'static str,
    pub items: Vec<SelectItem<Value>>,
    pub chosen: Value,
}

pub(super) struct SelectRow<Value: Clone + PartialEq + 'static> {
    state: Entity<SelectState<Vec<SelectItem<Value>>>>,
    shown: SelectContent<Value>,
    field_width: Rc<Cell<Pixels>>,
    _choices: Subscription,
}

impl<Value: Clone + PartialEq + 'static> SelectRow<Value> {
    pub fn new<Page: 'static>(
        content: SelectContent<Value>,
        place: &mut InWindow<'_, '_, Page>,
        on_choose: fn(&Page, Value, &mut Context<Page>),
    ) -> Self {
        let InWindow { window, cx } = place;
        let state = cx.new(|cx| {
            let state = SelectState::new(content.items.clone(), None, window, cx);
            state.searchable(content.offers_search)
        });
        state.update(*cx, |state, cx| {
            state.set_selected_value(&content.chosen, window, cx);
        });
        let choices = cx.subscribe(&state, move |page, _, event, cx| {
            let SelectEvent::Confirm(chosen) = event;
            chosen
                .iter()
                .for_each(|chosen| on_choose(page, chosen.clone(), cx));
        });
        Self {
            state,
            shown: content,
            field_width: Rc::default(),
            _choices: choices,
        }
    }

    pub fn show<Page: 'static>(
        &mut self,
        content: SelectContent<Value>,
        place: &mut InWindow<'_, '_, Page>,
    ) {
        if self.shown == content {
            return;
        }
        let InWindow { window, cx } = place;
        self.state.update(*cx, |state, cx| {
            state.set_items(content.items.clone(), window, cx);
            state.set_selected_value(&content.chosen, window, cx);
        });
        self.shown = content;
    }

    pub fn drawn(&self) -> Div {
        div().mb(sized(ROW_BOTTOM)).child(self.field())
    }

    pub fn switched_off(&self) -> Div {
        let field = SelectField {
            is_usable: false,
            ..self.field()
        };
        div().mb(sized(ROW_BOTTOM)).child(field)
    }

    fn field(&self) -> SelectField<Value> {
        SelectField {
            state: self.state.clone(),
            content: self.shown.clone(),
            width: Rc::clone(&self.field_width),
            is_usable: true,
        }
    }
}

#[derive(IntoElement)]
struct SelectField<Value: Clone + PartialEq + 'static> {
    state: Entity<SelectState<Vec<SelectItem<Value>>>>,
    content: SelectContent<Value>,
    width: Rc<Cell<Pixels>>,
    is_usable: bool,
}

impl<Value: Clone + PartialEq + 'static> SelectField<Value> {
    fn list_width(&self, window: &Window) -> Pixels {
        let names = self.content.items.iter().map(|item| &item.title);
        let widest_name = names
            .map(|name| natural_width(name, window))
            .fold(px(0.0), Pixels::max);
        (widest_name + drawn_length(SPACE_BESIDE_A_NAME, window))
            .max(self.width.get())
            .min(widest_list(window))
    }

    fn cut_name(&self, window: &Window) -> Option<SharedString> {
        let chosen = self
            .content
            .items
            .iter()
            .find(|item| item.value == self.content.chosen)?;
        let place = NamePlace {
            name: chosen.title.clone(),
            room: self.width.get() - drawn_length(SPACE_BESIDE_A_NAME, window),
        };
        place.cuts_the_name(window).then_some(place.name)
    }
}

impl<Value: Clone + PartialEq + 'static> RenderOnce for SelectField<Value> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let list_width = self.list_width(window);
        let cut_name = self.cut_name(window);
        let label = self.content.label;
        let width = self.width;
        let look = ClickLook::button_without_border(cx.global::<WindowColours>());
        let select = Select::new(&self.state)
            .accessibility_label(label)
            .small()
            .w_full()
            .menu_width(list_width)
            .disabled(!self.is_usable);
        div()
            .id(label)
            .debug_selector(move || label.into())
            .rounded(sized(CORNER))
            .reacts_to_clicks(look)
            .on_prepaint(move |bounds, _, _| width.set(bounds.size.width))
            .child(select)
            .when_some(cut_name, |field, name| {
                field.tooltip(move |window, cx| Tooltip::new(name.clone()).build(window, cx))
            })
    }
}
