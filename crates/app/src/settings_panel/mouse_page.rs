use gpui::{
    App, Context, Entity, IntoElement, ParentElement as _, Render, Subscription, Window, div,
};
use omegaterm_engine::contract::settings::{
    MouseSettings, RightClick, SettingChange, SettingsRequest,
};

use crate::application::state::Application;

use super::controls::{Choice, SegmentedLook, checkbox, heading, hint, segmented};

const PASTE_HINT: &str = "Shift+right-click, or the dots in a pane's header, still open the menu.";
const COPY_FIRST_HINT: &str = " If text is selected, right-click copies it first.";
const MENU_HINT: &str = "The menu has Copy and Paste at the top.";

pub(super) struct MousePage {
    application: Entity<Application>,
    _application_changed: Subscription,
}

impl MousePage {
    pub fn new(application: &Entity<Application>, cx: &mut Context<Self>) -> Self {
        Self {
            application: application.clone(),
            _application_changed: cx.observe(application, |_, _, cx| cx.notify()),
        }
    }

    fn change(&self, change: SettingChange, cx: &App) {
        self.application
            .read(cx)
            .change_settings(SettingsRequest::Change(change));
    }
}

fn right_click_hint(mouse: &MouseSettings) -> String {
    match (mouse.right_click, mouse.copy_on_select) {
        (RightClick::Menu, _) => MENU_HINT.into(),
        (RightClick::Paste, true) => PASTE_HINT.into(),
        (RightClick::Paste, false) => format!("{PASTE_HINT}{COPY_FIRST_HINT}"),
    }
}

impl Render for MousePage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let application = self.application.read(cx);
        let colours = *application.appearance().colours();
        let mouse = application.settings().mouse.clone();
        let look = SegmentedLook {
            name: "Right-click in a pane",
            colours: &colours,
        };
        let choices = [
            (RightClick::Paste, "Pastes"),
            (RightClick::Menu, "Opens a menu"),
        ]
        .map(|(value, label)| Choice {
            label,
            is_chosen: value == mouse.right_click,
            value,
        });
        let right_click = segmented(&look, choices, |chosen| {
            cx.listener(move |page, _, _, cx| page.change(SettingChange::RightClick(chosen), cx))
        });
        let toggle = |change: fn(bool) -> SettingChange| {
            cx.listener(move |page, is_on: &bool, _, cx| page.change(change(*is_on), cx))
        };
        div()
            .child(heading("Selecting text"))
            .child(
                checkbox(
                    "copy-on-select",
                    "Copies it straight away",
                    mouse.copy_on_select,
                )
                .on_click(toggle(SettingChange::CopyOnSelect)),
            )
            .child(heading("Right-click in a pane"))
            .child(right_click)
            .child(hint(right_click_hint(&mouse), &colours))
            .child(
                checkbox(
                    "warn-before-pasting",
                    "Warn before pasting several lines",
                    mouse.warn_before_pasting,
                )
                .on_click(toggle(SettingChange::WarnBeforePasting)),
            )
            .child(heading("Ctrl+C on Windows"))
            .child(
                checkbox(
                    "ctrl-c-copies",
                    "Copies if text is selected, otherwise stops the command",
                    mouse.ctrl_c_copies,
                )
                .on_click(toggle(SettingChange::CtrlCCopies)),
            )
    }
}
