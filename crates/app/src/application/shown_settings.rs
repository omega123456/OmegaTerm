use std::time::{Duration, Instant};

use gpui::ease_out_quint;
use omegaterm_engine::contract::remembered_state::SettingsPage;

const TIME_TO_ARRIVE: Duration = Duration::from_millis(180);
const WHOLE: f32 = 1.0;

#[derive(Clone, Copy, Debug)]
pub struct ShownSettings {
    pub page: SettingsPage,
    arrival_started: Option<Instant>,
}

impl ShownSettings {
    pub const fn arriving(page: SettingsPage, now: Instant) -> Self {
        Self {
            page,
            arrival_started: Some(now),
        }
    }

    pub const fn arrived(page: SettingsPage) -> Self {
        Self {
            page,
            arrival_started: None,
        }
    }

    pub const fn with_page(self, page: SettingsPage) -> Self {
        Self { page, ..self }
    }

    pub const fn is_arriving(self) -> bool {
        self.arrival_started.is_some()
    }

    pub fn has_had_time_to_arrive(self, now: Instant) -> bool {
        self.share_of_time(now) >= WHOLE
    }

    pub fn share_arrived(self, now: Instant) -> f32 {
        ease_out_quint()(self.share_of_time(now))
    }

    fn share_of_time(self, now: Instant) -> f32 {
        let Some(started) = self.arrival_started else {
            return WHOLE;
        };
        let elapsed = now.saturating_duration_since(started);
        elapsed.div_duration_f32(TIME_TO_ARRIVE).min(WHOLE)
    }
}
