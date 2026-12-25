use gpui::{
    App, ClickEvent, Div, Entity, FontWeight, IntoElement, ParentElement as _, SharedString,
    Stateful, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _,
};
use omegaterm_engine::contract::settings::{SettingChange, SettingName, SettingsRequest};

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::state::Application;
use crate::icons::ControlIcon;
use crate::window::controls::{SMALL_TEXT_SIZE, SMALL_TOOL_SIZE, ToolLook, tool_button};

use super::setting_texts::{name_of, value_text};

const TITLE_GAP: f32 = 8.0;
const TITLE_BOTTOM: f32 = 4.0;
const SPACE_AROUND_A_CONTROL: f32 = 8.0;
const HEADING_TOP: f32 = 12.0;

pub(super) struct ResetLook {
    pub id: String,
    pub label: String,
}

pub(super) fn reset_button(look: ResetLook, colours: &WindowColours) -> Stateful<Div> {
    let look = ToolLook {
        id: SharedString::from(look.id).into(),
        icon: ControlIcon::Reset,
        label: look.label.into(),
    };
    tool_button(look, colours).size(sized(SMALL_TOOL_SIZE))
}

pub(super) fn space_for_reset(button: Option<impl IntoElement>) -> Div {
    div()
        .flex_none()
        .size(sized(SMALL_TOOL_SIZE))
        .children(button)
}

type MoveKeyboard = fn(&ClickEvent, &mut Window, &mut App);

pub(super) fn go_to_control_before(event: &ClickEvent, window: &mut Window, cx: &mut App) {
    if event.is_keyboard() {
        window.focus_prev(cx);
    }
}

fn go_to_control_after(event: &ClickEvent, window: &mut Window, cx: &mut App) {
    if event.is_keyboard() {
        window.focus_next(cx);
    }
}

fn default_text(default: &SettingChange) -> String {
    match default {
        SettingChange::PromptParts(_) => "Default order".into(),
        _ => format!("Default: {}", value_text(default)),
    }
}

pub(super) struct SettingTitle {
    pub setting: SettingName,
    pub label: &'static str,
    pub is_heading: bool,
    pub value: Option<String>,
}

impl SettingTitle {
    pub const fn heading(setting: SettingName, label: &'static str) -> Self {
        Self {
            setting,
            label,
            is_heading: true,
            value: None,
        }
    }

    pub const fn label(setting: SettingName, label: &'static str) -> Self {
        Self {
            setting,
            label,
            is_heading: false,
            value: None,
        }
    }

    pub fn with_value(self, value: String) -> Self {
        Self {
            value: Some(value),
            ..self
        }
    }
}

pub(super) struct Resetting<'drawing> {
    pub application: &'drawing Entity<Application>,
    pub is_usable: bool,
    pub cx: &'drawing App,
}

impl Resetting<'_> {
    pub fn colours(&self) -> &WindowColours {
        self.application.read(self.cx).appearance().colours()
    }

    fn change_to_default(&self, setting: SettingName) -> Option<SettingChange> {
        let application = self.application.read(self.cx);
        application
            .settings()
            .change_to_default(setting, application.platform())
    }

    pub fn title(&self, title: SettingTitle) -> Div {
        let default = self.change_to_default(title.setting);
        let default_text = default.as_ref().map(default_text);
        let quiet = self.colours().quiet;
        div()
            .flex()
            .items_center()
            .gap(sized(TITLE_GAP))
            .min_h(sized(SMALL_TOOL_SIZE))
            .mb(sized(TITLE_BOTTOM))
            .when(title.is_heading, |line| {
                line.mt(sized(HEADING_TOP))
                    .font_weight(FontWeight::SEMIBOLD)
            })
            .child(div().min_w_0().child(title.label))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_right()
                    .text_size(sized(SMALL_TEXT_SIZE))
                    .font_weight(FontWeight::NORMAL)
                    .text_color(quiet)
                    .children(default_text),
            )
            .children(
                title
                    .value
                    .map(|value| div().flex_none().text_color(quiet).child(value)),
            )
            .child(self.reset_of(title.setting, go_to_control_after))
    }

    pub fn beside(&self, setting: SettingName, control: impl IntoElement) -> Div {
        div()
            .flex()
            .items_center()
            .my(sized(SPACE_AROUND_A_CONTROL))
            .child(div().flex_1().min_w_0().child(control))
            .child(self.reset_of(setting, go_to_control_before))
    }

    fn reset_of(&self, setting: SettingName, move_keyboard: MoveKeyboard) -> Div {
        let default = self.change_to_default(setting);
        let Some(default) = default.filter(|_| self.is_usable) else {
            return space_for_reset(None::<Div>);
        };
        let look = ResetLook {
            id: format!("reset-{setting}"),
            label: format!("Reset {}", with_new_value(setting, &default)),
        };
        let application = self.application.clone();
        let button = reset_button(look, self.colours()).on_click(move |event, window, cx| {
            let reset = SettingsRequest::ChangeInOneStep(vec![default.clone()]);
            application.read(cx).change_settings(reset);
            move_keyboard(event, window, cx);
        });
        space_for_reset(Some(button))
    }
}

pub(super) fn with_new_value(setting: SettingName, value: &SettingChange) -> String {
    format!("{} to {}", name_of(setting), value_text(value))
}
