use gpui::{Context, Window};

pub struct InWindow<'turn, 'app, View> {
    pub window: &'turn mut Window,
    pub cx: &'turn mut Context<'app, View>,
}
