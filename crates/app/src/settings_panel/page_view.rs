use gpui::{AnyView, AppContext as _, Entity, ScrollHandle};
use omegaterm_engine::contract::remembered_state::SettingsPage;

use crate::application::state::Application;
use crate::window::in_window::InWindow;

use super::SettingsPanel;
use super::alerts_page::AlertsPage;
use super::general_page::GeneralPage;
use super::keys_page::KeysPage;
use super::look_page::LookPage;
use super::mouse_page::MousePage;
use super::page_reset::PageReset;
use super::prompt_page::PromptPage;

#[derive(Clone)]
pub(super) struct PageParts {
    pub application: Entity<Application>,
    pub scroll: ScrollHandle,
}

pub(super) struct PageView {
    pub page: SettingsPage,
    pub view: AnyView,
    pub reset: Entity<PageReset>,
    pub keys_page: Option<Entity<KeysPage>>,
}

impl PageView {
    pub fn new(
        page: SettingsPage,
        parts: &PageParts,
        place: &mut InWindow<'_, '_, SettingsPanel>,
    ) -> Self {
        let InWindow { window, cx } = place;
        let application = &parts.application;
        let reset = cx.new(|cx| PageReset::new(page, parts, cx));
        let view = match page {
            SettingsPage::General => cx
                .new(|cx| GeneralPage::new(application, window, cx))
                .into(),
            SettingsPage::Look => cx.new(|cx| LookPage::new(parts, window, cx)).into(),
            SettingsPage::Prompt => cx.new(|cx| PromptPage::new(application, window, cx)).into(),
            SettingsPage::Mouse => cx.new(|cx| MousePage::new(application, cx)).into(),
            SettingsPage::Alerts => cx.new(|cx| AlertsPage::new(application, window, cx)).into(),
            SettingsPage::Keys => {
                let keys_page = cx.new(|cx| KeysPage::new(application, window, cx));
                return Self {
                    page,
                    view: keys_page.clone().into(),
                    reset,
                    keys_page: Some(keys_page),
                };
            }
        };
        Self {
            page,
            view,
            reset,
            keys_page: None,
        }
    }
}
