use gpui::{CursorStyle, TestAppContext};

pub fn shown_pointer_style(cx: &TestAppContext) -> CursorStyle {
    let state = cx.read(|cx| cx.debug_state());
    let style = state["windows"][0]["cursor_style"].clone();
    serde_json::from_value(style).unwrap()
}
