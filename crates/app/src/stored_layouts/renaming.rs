use gpui::{
    AnyElement, AppContext as _, Context, Div, Entity, InteractiveElement as _, IntoElement as _,
    ParentElement as _, Styled as _, Subscription,
};
use gpui_component::input::{Escape, InputEvent, InputState};
use omegaterm_engine::contract::stored_layouts::{SavedLayout, StoredLayoutId};

use crate::appearance::WindowColours;
use crate::application::stored_layouts::NewLayoutName;
use crate::window::in_window::InWindow;
use crate::window::name_field::NameField;

use super::entry_row::entry_line;
use super::layouts_list::LayoutsList;

pub(super) struct RenamedLayout {
    pub id: StoredLayoutId,
    field: Entity<InputState>,
    _events: Subscription,
}

impl LayoutsList {
    pub(super) fn start_renaming(&mut self, layout: &SavedLayout, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        let name = layout.name.clone();
        let field = cx.new(|cx| InputState::new(window, cx).default_value(name));
        field.update(cx, |field, cx| {
            field.focus(window, cx);
            field.select_all(window, cx);
        });
        let events = cx.subscribe_in(&field, window, |list, _, event, window, cx| match event {
            InputEvent::PressEnter { .. } => list.finish_renaming(InWindow { window, cx }),
            InputEvent::Blur => list.save_new_name(cx),
            InputEvent::Change | InputEvent::Focus => {}
        });
        self.renamed = Some(RenamedLayout {
            id: layout.id.clone(),
            field,
            _events: events,
        });
        cx.notify();
    }

    fn finish_renaming(&mut self, place: InWindow<'_, '_, Self>) {
        self.save_new_name(place.cx);
        place.window.focus(&self.focus, place.cx);
    }

    fn save_new_name(&mut self, cx: &mut Context<Self>) {
        let Some(renamed) = self.renamed.take() else {
            return;
        };
        let new_name = NewLayoutName {
            id: renamed.id,
            name: renamed.field.read(cx).value().to_string(),
        };
        self.application.update(cx, |application, cx| {
            application.rename_layout(new_name, cx);
        });
        cx.notify();
    }

    fn cancel_renaming(&mut self, place: InWindow<'_, '_, Self>) {
        self.renamed = None;
        place.cx.stop_propagation();
        place.window.focus(&self.focus, place.cx);
        place.cx.notify();
    }

    pub(super) fn renaming_row(
        &self,
        layout: &SavedLayout,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let renamed = self
            .renamed
            .as_ref()
            .filter(|renamed| renamed.id == layout.id)?;
        let colours = self.colours(cx);
        let field = name_input(&renamed.field, &colours)
            .flex_1()
            .min_w_0()
            .capture_action(cx.listener(|list, _: &Escape, window, cx| {
                list.cancel_renaming(InWindow { window, cx });
            }));
        let row = entry_line(&layout.layout, &colours).child(field);
        Some(row.into_any_element())
    }
}

pub(super) fn name_input(field: &Entity<InputState>, colours: &WindowColours) -> Div {
    let name = NameField {
        field,
        selector: "layout-name",
        label: "Name",
        is_switched_off: false,
    };
    name.drawn(colours)
}
