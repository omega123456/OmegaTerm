use gpui::{
    AppContext as _, Context, Div, Entity, ParentElement as _, Pixels, Styled as _, Subscription,
    div,
};
use gpui_component::slider::{Slider, SliderEvent, SliderState};
use omegaterm_engine::contract::settings::{
    LookSettings, NumberLimits, SettingChange, SettingName,
};

use crate::app_zoom::sized;
use crate::application::state::Application;
use crate::settings_panel::resetting::{Resetting, SettingTitle};
use crate::window::in_window::InWindow;

use super::LookPage;

const HUNDREDTHS: f64 = 100.0;
const SLIDER_HEIGHT: f32 = 24.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum LookNumber {
    FontSize,
    LineHeight,
    PanePadding,
    Opacity,
}

impl LookNumber {
    pub const ALL: [Self; 4] = [
        Self::FontSize,
        Self::LineHeight,
        Self::PanePadding,
        Self::Opacity,
    ];

    const fn label(self) -> &'static str {
        match self {
            Self::FontSize => "Font size",
            Self::LineHeight => "Line height",
            Self::PanePadding => "Space around text",
            Self::Opacity => "Background opacity",
        }
    }

    const fn setting(self) -> SettingName {
        match self {
            Self::FontSize => SettingName::FontSize,
            Self::LineHeight => SettingName::LineHeight,
            Self::PanePadding => SettingName::PanePadding,
            Self::Opacity => SettingName::Opacity,
        }
    }

    const fn unit(self) -> &'static str {
        match self {
            Self::FontSize | Self::PanePadding => " px",
            Self::LineHeight => "",
            Self::Opacity => "%",
        }
    }

    const fn limits(self) -> NumberLimits {
        match self {
            Self::FontSize => NumberLimits::FONT_SIZE,
            Self::LineHeight => NumberLimits::LINE_HEIGHT,
            Self::PanePadding => NumberLimits::PANE_PADDING,
            Self::Opacity => NumberLimits::OPACITY,
        }
    }

    fn value_in(self, look: &LookSettings) -> f64 {
        match self {
            Self::FontSize => look.font_size,
            Self::LineHeight => look.line_height,
            Self::PanePadding => look.pane_padding.into(),
            Self::Opacity => look.opacity.into(),
        }
    }

    fn change_to(self, value: f64) -> SettingChange {
        match self {
            Self::FontSize => SettingChange::FontSize(value),
            Self::LineHeight => SettingChange::LineHeight(value),
            Self::PanePadding => SettingChange::PanePadding(whole_number(value)),
            Self::Opacity => SettingChange::Opacity(whole_number(value)),
        }
    }

    fn on_a_step(self, value: f32) -> f64 {
        let step = self.limits().step;
        let stepped = (f64::from(value) / step).round() * step;
        (stepped * HUNDREDTHS).round() / HUNDREDTHS
    }
}

fn whole_number(value: f64) -> u8 {
    u8::try_from(usize::from(Pixels::from(value))).unwrap_or(u8::MAX)
}

fn shorter(value: f64) -> f32 {
    Pixels::from(value).as_f32()
}

pub(super) struct NumberSlider {
    pub number: LookNumber,
    state: Entity<SliderState>,
    is_dragged: bool,
    _changes: Subscription,
}

impl NumberSlider {
    pub fn new(
        number: LookNumber,
        application: &Entity<Application>,
        place: &mut InWindow<'_, '_, LookPage>,
    ) -> Self {
        let cx = &mut *place.cx;
        let value = number.value_in(&application.read(cx).settings().look);
        let limits = number.limits();
        let state = cx.new(|_| {
            SliderState::new()
                .min(shorter(limits.minimum))
                .max(shorter(limits.maximum))
                .step(shorter(limits.step))
                .default_value(shorter(value))
        });
        let changes = cx.subscribe(&state, move |page, _, event, cx| {
            page.move_slider(&SliderMove::new(number, event), cx);
        });
        Self {
            number,
            state,
            is_dragged: false,
            _changes: changes,
        }
    }

    pub fn follow(
        &self,
        application: &Entity<Application>,
        place: &mut InWindow<'_, '_, LookPage>,
    ) {
        let InWindow { window, cx } = place;
        let value = shorter(self.number.value_in(&application.read(cx).settings().look));
        let is_shown = self.state.read(cx).value().end() == value;
        if self.is_dragged || is_shown {
            return;
        }
        self.state
            .update(*cx, |state, cx| state.set_value(value, window, cx));
    }

    pub fn drawn(&self, resetting: &Resetting<'_>) -> Div {
        let label = self.number.label();
        let look = &resetting.application.read(resetting.cx).settings().look;
        let value = self.number.value_in(look);
        let text = format!("{value}{}", self.number.unit());
        let title = SettingTitle::label(self.number.setting(), label).with_value(text);
        div().child(resetting.title(title).mb_0()).child(
            div()
                .flex()
                .items_center()
                .h(sized(SLIDER_HEIGHT))
                .child(Slider::new(&self.state).accessibility_label(label).w_full()),
        )
    }
}

struct SliderMove {
    number: LookNumber,
    value: f32,
    is_dragged: bool,
}

impl SliderMove {
    fn new(number: LookNumber, event: &SliderEvent) -> Self {
        let (SliderEvent::Change(value) | SliderEvent::Release(value)) = event;
        Self {
            number,
            value: value.end(),
            is_dragged: matches!(event, SliderEvent::Change(_)),
        }
    }
}

impl LookPage {
    fn move_slider(&mut self, moved: &SliderMove, cx: &Context<Self>) {
        let SliderMove {
            number,
            value,
            is_dragged,
        } = *moved;
        let slider = self
            .sliders
            .iter_mut()
            .find(|slider| slider.number == number);
        if let Some(slider) = slider {
            slider.is_dragged = is_dragged;
        }
        let wanted = number.on_a_step(value);
        let current = number.value_in(&self.application.read(cx).settings().look);
        if wanted != current {
            self.change(number.change_to(wanted), cx);
        }
    }
}
