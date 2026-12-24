use gpui::{App, Global};

#[cfg(target_os = "macos")]
#[path = "control_paste/macos.rs"]
mod native;
#[cfg(windows)]
#[path = "control_paste/windows.rs"]
mod native;

#[derive(Clone, Copy, Default)]
pub struct ClipboardFormats {
    pub has_plain_text: bool,
    pub has_image: bool,
    pub has_files: bool,
}

impl ClipboardFormats {
    fn lets_the_app_paste_text(self) -> bool {
        self.has_plain_text && !self.has_image && !self.has_files
    }
}

pub(crate) enum ControlPaste {
    Text(String),
    Image,
}

pub struct ClipboardInspection {
    pub formats: Box<dyn Fn() -> Option<ClipboardFormats>>,
    pub change_count: Box<dyn Fn() -> Option<u64>>,
}

impl Global for ClipboardInspection {}

pub(crate) fn read_control_paste(cx: &App) -> Option<ControlPaste> {
    let inspection = cx.try_global::<ClipboardInspection>();
    let change_count =
        || inspection.map_or_else(native::change_count, |source| (source.change_count)());
    let before = change_count()?;
    let formats = inspection.map_or_else(native::formats, |source| (source.formats)())?;
    let stayed_the_same = || change_count() == Some(before);
    if !stayed_the_same() {
        return None;
    }
    if formats.has_image {
        return Some(ControlPaste::Image);
    }
    if !formats.lets_the_app_paste_text() {
        return None;
    }
    let text = cx.read_from_clipboard()?.text()?;
    stayed_the_same().then_some(ControlPaste::Text(text))
}
