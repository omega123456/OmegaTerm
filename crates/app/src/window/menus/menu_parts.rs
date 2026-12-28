use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Div, Entity, FontWeight, InteractiveElement as _, IntoElement,
    KeyBinding, ParentElement as _, Pixels, Rems, Role, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, actions, div, rems,
};
use gpui_component::menu::PopupMenuItem;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::state::Application;
use crate::window::click_look::{ClickLook, ReactsToClicks as _};
use crate::window::controls::{FocusOutline as _, SMALL_TEXT_SIZE, layer_that_shows_clicks};
use crate::window::whole_name::name_told_whole_when_cut;

const SPACE_BESIDE_A_LINE: Rems = rems(0.5);
const CHOICE_CONTEXT: &str = "MenuChoice";
const ITEM_HEIGHT: f32 = 32.0;
const TEXT_SIZE: f32 = 13.0;
const GAP: f32 = 12.0;
const CHOICE_SIZE: f32 = 28.0;
const CHOICE_GAP: f32 = 4.0;

actions!(menu_choice, [ChooseThis, NextChoice, PreviousChoice]);

pub fn bind_choice_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("enter", ChooseThis, Some(CHOICE_CONTEXT)),
        KeyBinding::new("space", ChooseThis, Some(CHOICE_CONTEXT)),
        KeyBinding::new("right", NextChoice, Some(CHOICE_CONTEXT)),
        KeyBinding::new("left", PreviousChoice, Some(CHOICE_CONTEXT)),
    ]);
}

pub struct MenuParts<'state> {
    pub application: &'state Entity<Application>,
    pub state: &'state Application,
    pub widest_line: Pixels,
}

pub struct ChoiceParts {
    application: Entity<Application>,
    pub colours: WindowColours,
}

pub struct ActionOfPane {
    pub action: ShortcutAction,
    pub pane: Option<PaneId>,
}

pub struct ItemText {
    pub label: SharedString,
    pub note: Option<SharedString>,
}

pub struct ChoiceName {
    pub label: SharedString,
    pub is_chosen: bool,
}

impl ItemText {
    pub fn plain(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            note: None,
        }
    }
}

impl MenuParts<'_> {
    pub fn colours(&self) -> WindowColours {
        *self.state.appearance().colours()
    }

    pub fn with_keys(&self, label: impl Into<SharedString>, action: ShortcutAction) -> ItemText {
        ItemText {
            label: label.into(),
            note: self.state.keys_text(action).map(SharedString::from),
        }
    }

    pub fn action_text(&self, action: ShortcutAction) -> ItemText {
        self.with_keys(action.label(), action)
    }

    pub fn action_item(
        &self,
        wanted: ActionOfPane,
        run: impl Fn(&mut Application, &mut Context<Application>) + 'static,
    ) -> PopupMenuItem {
        let ActionOfPane { action, pane } = wanted;
        let availability = self.state.availability_of(action, pane);
        self.item(self.action_text(action), run)
            .disabled(!availability.is_available())
    }

    pub fn item(
        &self,
        text: ItemText,
        run: impl Fn(&mut Application, &mut Context<Application>) + 'static,
    ) -> PopupMenuItem {
        let colours = self.colours();
        let application = self.application.clone();
        let label = text.label.clone();
        let widest_line = self.widest_line;
        PopupMenuItem::element(move |_, _| {
            let line = item_line(&text, &colours);
            clickable_line(&text.label, line, &colours).max_w(widest_line)
        })
        .accessibility_label(label)
        .on_click(move |_, _, cx| application.update(cx, &run))
    }

    pub fn choices(&self) -> ChoiceParts {
        ChoiceParts {
            application: self.application.clone(),
            colours: self.colours(),
        }
    }
}

impl ChoiceParts {
    pub fn choice(
        &self,
        name: ChoiceName,
        choose: impl Fn(&mut Application, &mut Context<Application>) + 'static,
    ) -> Stateful<Div> {
        let choose = self.chooses_and_types(choose);
        let choose_by_keyboard = Rc::clone(&choose);
        let selector = name.label.to_string();
        div()
            .id(name.label.clone())
            .debug_selector(move || selector)
            .key_context(CHOICE_CONTEXT)
            .focusable()
            .tab_stop(true)
            .role(Role::MenuItemRadio)
            .aria_label(name.label)
            .aria_toggled(name.is_chosen.into())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(sized(CHOICE_SIZE))
            .focus_outline(&self.colours)
            .reacts_to_clicks(ClickLook::button_without_border(&self.colours))
            .on_action(move |_: &ChooseThis, _, cx| choose_by_keyboard(cx))
            .on_action(|_: &PreviousChoice, window, cx| window.focus_prev(cx))
            .on_action(|_: &NextChoice, window, cx| window.focus_next(cx))
            .on_click(move |_, _, cx| choose(cx))
    }

    fn chooses_and_types(
        &self,
        choose: impl Fn(&mut Application, &mut Context<Application>) + 'static,
    ) -> Rc<dyn Fn(&mut App)> {
        let application = self.application.clone();
        let choose_and_type = move |application: &mut Application,
                                    cx: &mut Context<Application>| {
            choose(application, cx);
            application.give_keyboard_to_pane(cx);
        };
        Rc::new(move |cx| application.update(cx, &choose_and_type))
    }
}

pub fn row_of_choices(build: impl Fn() -> Vec<Stateful<Div>> + 'static) -> PopupMenuItem {
    PopupMenuItem::element(move |_, _| {
        div()
            .flex()
            .flex_wrap()
            .gap(sized(CHOICE_GAP))
            .py(sized(CHOICE_GAP))
            .children(build())
    })
    .disabled(true)
}

pub fn clickable_line(
    label: &SharedString,
    line: impl IntoElement,
    colours: &WindowColours,
) -> Div {
    let look = ClickLook::row_filled_by_the_kit(colours);
    let whole_row = layer_that_shows_clicks(format!("menu item: {label}"), look)
        .left(-SPACE_BESIDE_A_LINE)
        .right(-SPACE_BESIDE_A_LINE);
    div()
        .relative()
        .flex()
        .w_full()
        .min_w_0()
        .child(whole_row)
        .child(line)
}

pub fn item_line(text: &ItemText, colours: &WindowColours) -> AnyElement {
    let label = name_told_whole_when_cut(text.label.clone()).min_w_0();
    let note = text.note.clone().map(|note| {
        let selector = format!("{}: {note}", text.label);
        quiet_note(note, colours).debug_selector(move || selector)
    });
    line_with(label, note)
}

pub fn line_with(label: impl IntoElement, note: Option<Div>) -> AnyElement {
    div()
        .flex()
        .w_full()
        .min_w_0()
        .min_h(sized(ITEM_HEIGHT))
        .items_center()
        .justify_between()
        .gap(sized(GAP))
        .text_size(sized(TEXT_SIZE))
        .font_weight(FontWeight::NORMAL)
        .child(label)
        .children(note)
        .into_any_element()
}

pub fn quiet_note(note: SharedString, colours: &WindowColours) -> Div {
    div()
        .flex_none()
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colours.quiet)
        .child(note)
}
