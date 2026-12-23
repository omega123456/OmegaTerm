use gpui::{
    AppContext as _, Context, Div, Entity, ParentElement as _, SharedString, Styled as _,
    Subscription, div, px,
};
use gpui_component::Sizable as _;
use gpui_component::searchable_list::SearchableListItem;
use gpui_component::select::{Select, SelectEvent, SelectState};

use crate::window::in_window::InWindow;

use super::controls::labelled_row;

const WIDTH: f32 = 168.0;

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
        let select = Select::new(&self.state)
            .accessibility_label(self.shown.label)
            .small()
            .w(px(WIDTH));
        labelled_row(self.shown.label, div().flex_none().child(select))
    }
}
