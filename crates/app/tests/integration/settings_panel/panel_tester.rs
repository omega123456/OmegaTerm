use std::ops::{Deref, DerefMut};
use std::sync::Arc;

use gpui::TestAppContext;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::settings::{SettingChange, Settings, SettingsRequest};

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

pub struct PanelTester<'test> {
    window: WindowTester<'test>,
}

impl<'test> Deref for PanelTester<'test> {
    type Target = WindowTester<'test>;

    fn deref(&self) -> &Self::Target {
        &self.window
    }
}

impl DerefMut for PanelTester<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.window
    }
}

impl<'test> PanelTester<'test> {
    pub fn open(page: SettingsPage, cx: &'test mut TestAppContext) -> Self {
        Self::open_with(SampleSetup::default(), page, cx)
    }

    pub fn open_with(
        setup: SampleSetup,
        page: SettingsPage,
        cx: &'test mut TestAppContext,
    ) -> Self {
        let mut window = WindowTester::open(setup, cx);
        window.cx.update(|_, cx| cx.set_reduce_motion(true));
        window.change(|application, cx| application.open_settings(page, cx));
        Self { window }
    }

    pub fn use_settings(&mut self, settings: Settings) {
        self.receive(Event::SettingsChanged(Arc::new(settings)));
    }

    pub fn use_control(&mut self, label: &str, keys: &str) {
        self.go_to_with_tab_key(label);
        self.press(keys);
    }

    pub fn type_instead(&mut self, text: &str) {
        self.press("cmd-a backspace");
        self.cx.simulate_input(text);
        self.cx.run_until_parked();
    }

    pub fn text_in_field(&mut self, label: &str) -> String {
        let elements = self.accessible_elements();
        let field = elements.iter().find(|element| element.label() == label);
        field.unwrap().state("value").as_str().unwrap().into()
    }

    pub fn assert_changed(&self, change: &SettingChange) {
        let wanted = SettingsRequest::Change(change.clone());
        assert!(self.has_requested(&wanted), "{change:?} was not requested");
    }

    pub fn assert_changed_in_one_step(&self, changes: &[SettingChange]) {
        let wanted = SettingsRequest::ChangeInOneStep(changes.to_vec());
        assert!(
            self.has_requested(&wanted),
            "{changes:?} were not requested"
        );
    }

    pub fn has_requested(&self, wanted: &SettingsRequest) -> bool {
        self.has_sent(|request| {
            *request == omegaterm_engine::contract::requests::Request::Settings(wanted.clone())
        })
    }
}
