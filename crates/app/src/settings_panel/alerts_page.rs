use gpui::{
    AnyElement, App, Context, Entity, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Subscription, Window, div,
};
use omegaterm_engine::contract::settings::{AlertSound, SettingChange, SettingsRequest};

use crate::alerts::permission::NotificationPermission;
use crate::appearance::WindowColours;
use crate::application::state::Application;

use super::controls::{Choice, SegmentedLook, heading, hint, segmented, wide_button};

const SOUND_HINT: &str = "Plays when a pane you can't see needs you, or finishes.";

pub(super) struct AlertsPage {
    application: Entity<Application>,
    _application_changed: Subscription,
}

impl AlertsPage {
    pub fn new(application: &Entity<Application>, cx: &mut Context<Self>) -> Self {
        Self {
            application: application.clone(),
            _application_changed: cx.observe(application, |_, _, cx| cx.notify()),
        }
    }

    fn choose_sound(&self, sound: AlertSound, cx: &App) {
        self.application
            .read(cx)
            .change_settings(SettingsRequest::Change(SettingChange::Sound(sound)));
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
        let choices = [
            (AlertSound::Off, "Off"),
            (AlertSound::NeedsYou, "Needs you"),
            (AlertSound::All, "All alerts"),
        ]
        .map(|(value, label)| Choice {
            label,
            is_chosen: value == sound,
            value,
        });
        let sounds = segmented(&look, choices, |chosen| {
            cx.listener(move |page, _, _, cx| page.choose_sound(chosen, cx))
        });
        div()
            .child(heading("System notifications"))
            .child(hint(permission.explanation(), &colours))
            .children(self.permission_button(permission, &colours))
            .child(heading("Sound"))
            .child(sounds)
            .child(hint(SOUND_HINT, &colours))
    }
}
