use gpui::{
    App, Context, Div, Entity, FontWeight, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, div,
    prelude::FluentBuilder as _, px, Role,
};
use gpui_component::actions::{Confirm, SelectLeft, SelectRight};
use gpui_component::menu::PopupMenuItem;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::appearance::WindowColours;
use crate::application::events::PaneCommand;
use crate::application::state::Application;
use crate::window::controls::{FocusOutline as _, SMALL_TEXT_SIZE};

const ITEM_HEIGHT: f32 = 32.0;
const TEXT_SIZE: f32 = 13.0;
const GAP: f32 = 12.0;
const CHOICE_SIZE: f32 = 28.0;
const CHOICE_GAP: f32 = 4.0;

pub struct MenuParts {
    pub application: Entity<Application>,
    pub colours: WindowColours,
}

pub struct ItemText {
    pub label: SharedString,
    pub keys: Option<String>,
}

impl MenuParts {
    pub fn new(application: &Entity<Application>, cx: &App) -> Self {
        Self {
            application: application.clone(),
            colours: *application.read(cx).appearance().colours(),
        }
    }

    pub fn plain(&self, label: impl Into<SharedString>) -> ItemText {
        ItemText {
            label: label.into(),
            keys: None,
        }
    }

    pub fn with_keys(&self, label: &'static str, action: ShortcutAction, cx: &App) -> ItemText {
        ItemText {
            label: label.into(),
            keys: self.application.read(cx).keys_text(action),
        }
    }

    pub fn item(
        &self,
        text: ItemText,
        run: impl Fn(&mut Application, &mut Context<Application>) + 'static,
    ) -> PopupMenuItem {
        let colours = self.colours;
        let application = self.application.clone();
        let label = text.label.clone();
        PopupMenuItem::element(move |_, _| item_line(&text, &colours))
            .accessibility_label(label)
            .on_click(move |_, _, cx| application.update(cx, &run))
    }

    pub fn choice(
        &self,
        name: SharedString,
        is_chosen: bool,
        choose: impl Fn(&mut Application, &mut Context<Application>) + 'static,
    ) -> Stateful<Div> {
        let application = self.application.clone();
        let choose = std::rc::Rc::new(choose);
        let choose_by_keyboard = std::rc::Rc::clone(&choose);
        let keyboard_application = self.application.clone();
        div()
            .id(name.clone())
            .focusable()
            .tab_stop(true)
            .role(Role::MenuItemRadio)
            .aria_label(name)
            .aria_toggled(is_chosen.into())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(CHOICE_SIZE))
            .focus_outline(&self.colours)
            .on_action(move |_: &Confirm, _, cx| {
                keyboard_application.update(cx, |application, cx| choose_by_keyboard(application, cx));
            })
            .on_action(|_: &SelectLeft, window, cx| window.focus_prev(cx))
            .on_action(|_: &SelectRight, window, cx| window.focus_next(cx))
            .on_click(move |_, _, cx| {
                application.update(cx, |application, cx| choose(application, cx));
            })
    }
}

pub fn row_of_choices(choices: Vec<Stateful<Div>>) -> Div {
    div()
        .flex()
        .flex_wrap()
        .gap(px(CHOICE_GAP))
        .py(px(CHOICE_GAP))
        .children(choices)
}

fn item_line(text: &ItemText, colours: &WindowColours) -> gpui::AnyElement {
    let keys = text.keys.clone().map(|keys| {
        div()
            .flex_none()
            .text_size(px(SMALL_TEXT_SIZE))
            .text_color(colours.quiet)
            .child(keys)
    });
    div()
        .flex()
        .w_full()
        .min_h(px(ITEM_HEIGHT))
        .items_center()
        .justify_between()
        .gap(px(GAP))
        .text_size(px(TEXT_SIZE))
        .font_weight(FontWeight::NORMAL)
        .child(div().min_w_0().truncate().child(text.label.clone()))
        .children(keys)
        .into_any_element()
}

impl Application {
    pub fn command_pane(
        &mut self,
        wanted: crate::application::events::WantedPaneCommand,
        cx: &mut Context<Self>,
    ) {
        self.focus_pane(wanted.pane, cx);
        self.send_pane_command(wanted.command, cx);
    }
}

pub const COPY: PaneCommand = PaneCommand::Copy;
