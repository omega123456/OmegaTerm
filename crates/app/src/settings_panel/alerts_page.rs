use gpui::{
    AnyElement, App, Context, Div, Entity, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Subscription, Window, div,
};
use omegaterm_engine::contract::settings::{
    AlertSettings, AlertSound, NumberLimits, SettingChange, SettingName, SettingsRequest,
};

use crate::alerts::permission::NotificationPermission;
use crate::appearance::WindowColours;
use crate::application::state::Application;

use crate::window::controls::{CheckboxName, checkbox};
use crate::window::in_window::InWindow;

use super::controls::{SegmentedLook, choices_of, heading, hint, segmented, wide_button};
use super::resetting::{Resetting, SettingTitle};
use super::seconds_field::{SecondsSetting, seconds_row};
use super::setting_texts::sound_text;
use super::typed_field::{InUse, TypedField};

const SOUND_HINT: &str = "Plays when a pane you can't see needs you, or finishes.";

const COMMAND_ALERTS: CheckboxName = CheckboxName {
    id: "command-alerts",
    label: "Alert when a long command finishes",
};

#[derive(Clone, PartialEq)]
struct CommandAlertsFrom;

impl SecondsSetting for CommandAlertsFrom {
    const NAME: SettingName = SettingName::CommandAlertsFrom;
    const LABEL: &'static str = "Alert from, in seconds";
    const SELECTOR: &'static str = "command-alerts-from";
    const LIMITS: NumberLimits = NumberLimits::COMMAND_ALERTS_FROM_SECONDS;

    fn change_to(seconds: u16) -> SettingChange {
        SettingChange::CommandAlertsFrom(seconds)
    }
}

const fn commands_from_in_use(alerts: &AlertSettings) -> InUse<CommandAlertsFrom> {
    InUse {
        setting: CommandAlertsFrom,
        value: alerts.commands_from_seconds,
    }
}

pub(super) struct AlertsPage {
    application: Entity<Application>,
    commands_from: Entity<TypedField<CommandAlertsFrom>>,
    _application_changed: Subscription,
}

impl AlertsPage {
    pub fn new(
        application: &Entity<Application>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let commands_from = commands_from_in_use(&application.read(cx).settings().alerts);
        let place = &mut InWindow { window, cx };
        let commands_from = TypedField::new(commands_from, application, place);
        let mut page = Self {
            application: application.clone(),
            commands_from,
            _application_changed: cx.observe_in(application, window, |page, _, window, cx| {
                page.follow_application(InWindow { window, cx });
            }),
        };
        page.follow_application(InWindow { window, cx });
        page
    }

    fn follow_application(&mut self, mut place: InWindow<'_, '_, Self>) {
        let alerts = &self.application.read(place.cx).settings().alerts;
        let is_usable = alerts.commands;
        let commands_from = commands_from_in_use(alerts);
        TypedField::follow(&self.commands_from, commands_from, &mut place);
        TypedField::switch(&self.commands_from, is_usable, place.cx);
        place.cx.notify();
    }

    fn change(&self, change: SettingChange, cx: &App) {
        self.application
            .read(cx)
            .change_settings(SettingsRequest::Change(change));
    }

    fn commands(&self, resetting: &Resetting<'_>, cx: &Context<Self>) -> Div {
        let are_on = self.application.read(cx).settings().alerts.commands;
        let commands = checkbox(COMMAND_ALERTS, are_on, resetting.colours()).on_click(cx.listener(
            |page, are_on: &bool, _, cx| page.change(SettingChange::CommandAlerts(*are_on), cx),
        ));
        let limits = CommandAlertsFrom::LIMITS;
        let explanation = format!(
            "From {} to {}. Only for panes that you can't see.",
            limits.minimum, limits.maximum
        );
        div()
            .child(heading("Commands"))
            .child(resetting.beside(SettingName::CommandAlerts, commands))
            .child(seconds_row(&self.commands_from, explanation, resetting))
    }

    fn permission_button(
        &self,
        permission: NotificationPermission,
        colours: &WindowColours,
    ) -> Option<AnyElement> {
        let application = self.application.clone();
        match permission {
            NotificationPermission::NotAsked => Some(
                wide_button("turn-on-notifications", "Turn on", colours)
                    .on_click(move |_, _, cx| {
                        application.update(cx, Application::accept_notifications);
                    })
                    .into_any_element(),
            ),
            NotificationPermission::Denied => Some(
                wide_button("open-system-settings", "Open System Settings", colours)
                    .on_click(move |_, _, cx| application.read(cx).open_notification_settings(cx))
                    .into_any_element(),
            ),
            NotificationPermission::Unknown
            | NotificationPermission::Allowed
            | NotificationPermission::DecidedByWindows
            | NotificationPermission::NotInstalled => None,
        }
    }
}

impl Render for AlertsPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let application = self.application.read(cx);
        let colours = *application.appearance().colours();
        let permission = application.notification_permission();
        let sound = application.settings().alerts.sound;
        let look = SegmentedLook {
            name: "Sound",
            colours: &colours,
        };
        let choices = choices_of(AlertSound::ALL, sound, sound_text);
        let sounds = segmented(&look, choices, |chosen| {
            cx.listener(move |page, _, _, cx| page.change(SettingChange::Sound(chosen), cx))
        });
        let resetting = Resetting {
            application: &self.application,
            is_usable: true,
            cx,
        };
        div()
            .child(heading("System notifications"))
            .child(hint(permission.explanation(), &colours))
            .children(self.permission_button(permission, &colours))
            .child(self.commands(&resetting, cx))
            .child(resetting.title(SettingTitle::heading(SettingName::Sound, "Sound")))
            .child(sounds)
            .child(hint(SOUND_HINT, &colours))
    }
}
