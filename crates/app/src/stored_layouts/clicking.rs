use gpui::{App, ClickEvent, Context, Entity, Window};

use crate::application::state::Application;

pub(super) fn when_clicked(
    application: &Entity<Application>,
    change: impl Fn(&mut Application, &mut Context<Application>) + 'static,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let application = application.clone();
    move |_, _, cx| application.update(cx, |application, cx| change(application, cx))
}
