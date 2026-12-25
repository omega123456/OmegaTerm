use gpui::{
    App, Context, Entity, IntoElement, ParentElement as _, Render, Subscription, Window, div,
};
use omegaterm_engine::contract::settings::{
    MouseSettings, RightClick, SettingChange, SettingName, SettingsRequest,
};

use crate::application::state::Application;
use crate::window::controls::{CheckboxName, checkbox};

use super::controls::{SegmentedLook, choices_of, heading, hint, segmented};
use super::resetting::{Resetting, SettingTitle};
use super::setting_texts::right_click_text;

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
        let choices = choices_of(RightClick::ALL, mouse.right_click, right_click_text);
        let right_click = segmented(&look, choices, |chosen| {
            cx.listener(move |page, _, _, cx| page.change(SettingChange::RightClick(chosen), cx))
        });
        let toggle = |change: fn(bool) -> SettingChange| {
            cx.listener(move |page, is_on: &bool, _, cx| page.change(change(*is_on), cx))
        };
        let copy_on_select = checkbox(
            CheckboxName {
                id: "copy-on-select",
                label: "Copies it straight away",
            },
            mouse.copy_on_select,
            &colours,
        )
        .on_click(toggle(SettingChange::CopyOnSelect));
        let warn_before_pasting = checkbox(
            CheckboxName {
                id: "warn-before-pasting",
                label: "Warn before pasting several lines",
            },
            mouse.warn_before_pasting,
            &colours,
        )
        .on_click(toggle(SettingChange::WarnBeforePasting));
        let ctrl_c_copies = checkbox(
            CheckboxName {
                id: "ctrl-c-copies",
                label: "Copies if text is selected, otherwise stops the command",
            },
            mouse.ctrl_c_copies,
            &colours,
        )
        .on_click(toggle(SettingChange::CtrlCCopies));
        let right_click_title = SettingTitle::heading(SettingName::RightClick, look.name);
        let resetting = Resetting {
            application: &self.application,
            is_usable: true,
            cx,
        };
        div()
            .child(heading("Selecting text"))
            .child(resetting.beside(SettingName::CopyOnSelect, copy_on_select))
            .child(resetting.title(right_click_title))
            .child(right_click)
            .child(hint(right_click_hint(&mouse), &colours))
            .child(resetting.beside(SettingName::WarnBeforePasting, warn_before_pasting))
            .child(heading("Ctrl+C on Windows"))
            .child(resetting.beside(SettingName::CtrlCCopies, ctrl_c_copies))
    }
}
