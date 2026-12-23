use gpui::{App, Window, WindowAppearance};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SystemLook {
    pub is_dark: bool,
}

impl SystemLook {
    pub fn of(window: &Window) -> Self {
        Self::from(window.appearance())
    }
}

impl From<WindowAppearance> for SystemLook {
    fn from(appearance: WindowAppearance) -> Self {
        Self {
            is_dark: matches!(
                appearance,
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
        }
    }
}

pub fn follow_reduced_motion(cx: &mut App) {
    cx.set_reduce_motion(system_reduces_motion());
}

#[cfg(target_os = "macos")]
fn system_reduces_motion() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

#[cfg(windows)]
fn system_reduces_motion() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };
    use windows::core::BOOL;

    let mut shows_animations = BOOL::from(true);
    let answer = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut shows_animations).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    answer.is_ok() && !shows_animations.as_bool()
}
