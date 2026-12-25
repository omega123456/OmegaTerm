use std::mem::discriminant;

use gpui::Context;
use omegaterm_engine::contract::remembered_state::RememberRequest;
use omegaterm_engine::contract::requests::Request;

use crate::window::strip_notice::{StripAnswer, update_notice};
use crate::window::update_stage::{UpdateRequest, UpdateStage};

use super::events::ApplicationEvent;
use super::state::Application;

impl Application {
    pub fn ask_about_notifications(&mut self, asks: bool, cx: &mut Context<Self>) {
        self.strip.asks_about_notifications = asks;
        cx.notify();
    }

    pub fn show_update(&mut self, stage: UpdateStage, cx: &mut Context<Self>) {
        let is_new_kind = discriminant(&self.strip.update) != discriminant(&stage);
        self.strip.update = stage;
        if let Some(notice) = update_notice(&self.strip.update).filter(|_| is_new_kind) {
            self.say(notice.text, cx);
        }
        cx.notify();
    }

    pub fn answer_strip(&mut self, answer: StripAnswer, cx: &mut Context<Self>) {
        match answer {
            StripAnswer::OpenSettingsFile => self.open_settings_file(),
            StripAnswer::TurnOnNotifications => self.accept_notifications(cx),
            StripAnswer::DeclineNotifications => {
                self.ask_about_notifications(false, cx);
                self.request(Request::Remember(RememberRequest::NotificationsDeclined));
            }
            StripAnswer::DismissFolderNotice => self.dismiss_folder_notice(cx),
            StripAnswer::ChangeHook(request) => self.change_agent_hook(request),
            StripAnswer::Update(request) => self.answer_update(request, cx),
        }
    }

    pub fn answer_update(&mut self, request: UpdateRequest, cx: &mut Context<Self>) {
        match request {
            UpdateRequest::Restart => self.restart_when_agreed(cx),
            _ => cx.emit(ApplicationEvent::UpdateWanted(request)),
        }
    }
}
