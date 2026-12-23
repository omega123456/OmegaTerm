use gpui::{
    AnyElement, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement as _,
    MouseButton, ParentElement as _, Styled as _, Subscription, Window, div,
};
use gpui_component::Sizable as _;
use gpui_component::input::{Escape, Input, InputEvent, InputState};

use crate::app_zoom::sized;
use crate::application::events::RenamedItem;
use crate::application::state::Application;
use crate::window::in_window::InWindow;

use super::TabBar;

const FIELD_HEIGHT: f32 = 24.0;
const TEXT_SIZE: f32 = 13.0;
const FIELD_PADDING: f32 = 4.0;

pub struct Renaming {
    item: RenamedItem,
    field: Entity<InputState>,
    has_typed: bool,
    _events: Subscription,
}

impl TabBar {
    pub(super) fn start_renaming(&mut self, item: RenamedItem, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        self.make_names_visible(window, cx);
        let name = name_of(item, self.application.read(cx));
        let field = cx.new(|cx| InputState::new(window, cx).default_value(name));
        field.update(cx, |field, cx| {
            field.focus(window, cx);
            field.select_all(window, cx);
        });
        let events = cx.subscribe(&field, |tab_bar, _, event, cx| match event {
            InputEvent::PressEnter { .. } => tab_bar.finish_renaming(cx),
            InputEvent::Blur => tab_bar.save_new_name(cx),
            InputEvent::Change => tab_bar.note_typing(),
            InputEvent::Focus => {}
        });
        self.renaming = Some(Renaming {
            item,
            field,
            has_typed: false,
            _events: events,
        });
        cx.notify();
    }

    fn note_typing(&mut self) {
        if let Some(renaming) = &mut self.renaming {
            renaming.has_typed = true;
        }
    }

    fn make_names_visible(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.clear_filter(window, cx);
        if self.is_icon_only(cx) {
            self.update_application(cx, Application::switch_tab_bar);
        }
    }

    fn finish_renaming(&mut self, cx: &mut Context<Self>) {
        self.save_new_name(cx);
        self.update_application(cx, |application, cx| application.give_keyboard_to_pane(cx));
    }

    fn save_new_name(&mut self, cx: &mut Context<Self>) {
        let Some(renaming) = self.renaming.take() else {
            return;
        };
        cx.notify();
        if !renaming.has_typed {
            return;
        }
        let name = renaming.field.read(cx).value();
        self.change_workspace(cx, |workspace| match renaming.item {
            RenamedItem::Tab(tab) => workspace.with_renamed_tab(tab, &name),
            RenamedItem::Group(group) => workspace.with_renamed_group(group, &name),
        });
    }

    fn cancel_renaming(&mut self, cx: &mut Context<Self>) {
        self.renaming = None;
        self.update_application(cx, |application, cx| application.give_keyboard_to_pane(cx));
        cx.notify();
    }

    fn renaming_of(&self, item: RenamedItem) -> Option<&Renaming> {
        self.renaming
            .as_ref()
            .filter(|renaming| renaming.item == item)
    }

    pub(super) fn shows_row_buttons(&self, item: RenamedItem, cx: &Context<Self>) -> bool {
        !self.is_icon_only(cx) && self.renaming_of(item).is_none()
    }

    pub(super) fn name_field(
        &self,
        item: RenamedItem,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let renaming = self.renaming_of(item)?;
        let colours = self.colours(cx);
        Some(
            div()
                .debug_selector(|| "name-field".into())
                .w_full()
                .h(sized(FIELD_HEIGHT))
                .rounded(sized(FIELD_PADDING))
                .border_1()
                .border_color(colours.accent)
                .bg(colours.terminal)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .capture_action(cx.listener(|tab_bar, _: &Escape, _, cx| {
                    tab_bar.cancel_renaming(cx);
                }))
                .child(
                    Input::new(&renaming.field)
                        .aria_label("New name")
                        .appearance(false)
                        .h_full()
                        .px(sized(FIELD_PADDING))
                        .xsmall()
                        .text_size(sized(TEXT_SIZE)),
                )
                .into_any_element(),
        )
    }
}

fn name_of(item: RenamedItem, application: &Application) -> String {
    let workspace = application.workspace();
    let name = match item {
        RenamedItem::Tab(tab) => workspace.tab(tab).map(|tab| tab.name.clone()),
        RenamedItem::Group(group) => workspace.group(group).map(|group| group.name.clone()),
    };
    name.unwrap_or_default()
}
