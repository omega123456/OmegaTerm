use gpui::Context;
use omegaterm_engine::contract::remembered_state::RememberRequest;
use omegaterm_engine::contract::requests::Request;

use crate::window::strip_notice::StripAnswer;
use crate::window::update_stage::{UpdateRequest, UpdateStage};

use super::events::ApplicationEvent;
use super::state::Application;

impl Application {
    pub fn ask_about_notifications(&mut self, asks: bool, cx: &mut Context<Self>) {
        self.strip.asks_about_notifications = asks;
        cx.notify();
    }

    pub fn show_update(&mut self, stage: UpdateStage, cx: &mut Context<Self>) {
        self.strip.update = stage;
        cx.notify();
    }

    pub fn answer_strip(&mut self, answer: StripAnswer, cx: &mut Context<Self>) {
        match answer {
            StripAnswer::OpenSettingsFile => cx.open_with_system(&self.settings_file),
            StripAnswer::TurnOnNotifications => {
                self.ask_about_notifications(false, cx);
                cx.emit(ApplicationEvent::NotificationsAccepted);
            }
            StripAnswer::DeclineNotifications => {
                self.ask_about_notifications(false, cx);
                self.request(Request::Remember(RememberRequest::NotificationsDeclined));
            }
            StripAnswer::Update(UpdateRequest::Restart) => self.restart_when_agreed(cx),
            StripAnswer::Update(request) => cx.emit(ApplicationEvent::UpdateWanted(request)),
        }
    }
}
