use gpui::{App, Global, InteractiveElement, KeyDownEvent, KeyUpEvent, Keystroke};

const ENTER: &str = "enter";

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum HeldEnter {
    #[default]
    Heard,
    BeingPressed,
    Ignored,
}

impl Global for HeldEnter {}

pub fn ignore_this_enter_until_released(cx: &mut App) {
    cx.set_global(HeldEnter::BeingPressed);
}

pub fn ignore_enter_that_is_held(cx: &mut App) {
    cx.set_global(HeldEnter::Ignored);
}

pub fn is_ignored_enter(keystroke: &Keystroke, cx: &mut App) -> bool {
    if keystroke.is_modifier_key() {
        return false;
    }
    if keystroke.key != ENTER {
        cx.set_global(HeldEnter::Heard);
    }
    held_enter(cx) != HeldEnter::Heard
}

pub fn is_new_press_of_an_ignored_enter(event: &KeyDownEvent, cx: &mut App) -> bool {
    let is_new_press = event.keystroke.key == ENTER && !event.is_held;
    if held_enter(cx) != HeldEnter::Ignored || !is_new_press {
        return false;
    }
    cx.set_global(HeldEnter::Heard);
    true
}

pub fn finish_pressing_enter(cx: &mut App) {
    if held_enter(cx) == HeldEnter::BeingPressed {
        cx.set_global(HeldEnter::Ignored);
    }
}

fn held_enter(cx: &App) -> HeldEnter {
    cx.try_global().copied().unwrap_or_default()
}

fn hear_released_enter(event: &KeyUpEvent, cx: &mut App) {
    let is_ignored = held_enter(cx) != HeldEnter::Heard;
    if is_ignored && event.keystroke.key == ENTER {
        cx.set_global(HeldEnter::Heard);
        cx.stop_propagation();
    }
}

pub trait HearsReleasedEnter: InteractiveElement + Sized {
    fn hears_released_enter(self) -> Self {
        self.capture_key_up(|event, _, cx| hear_released_enter(event, cx))
    }
}

impl<Control: InteractiveElement + Sized> HearsReleasedEnter for Control {}
