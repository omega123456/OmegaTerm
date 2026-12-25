use gpui::{
    AnyElement, App, Context, Div, Entity, InteractiveElement as _, IntoElement as _,
    ParentElement as _, Role, Stateful, StatefulInteractiveElement as _, Styled as _, div,
    relative,
};
use omegaterm_engine::contract::agents::Percentage;

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::state::Application;
use crate::icons::control_icon;

use super::controls::{SMALL_TEXT_SIZE, ToolLook, main_button, text_button, tool_button};
use super::strip_notice::{StripAnswer, StripNotice};

const PADDING: f32 = 12.0;
const NARROW_PADDING: f32 = 4.0;
const GAP: f32 = 8.0;
const ICON_SIZE: f32 = 20.0;
const PROGRESS_HEIGHT: f32 = 6.0;
const FULL_PERCENTAGE: f32 = 100.0;

pub fn notice_strip<View: 'static>(
    application: &Entity<Application>,
    cx: &Context<View>,
) -> Option<AnyElement> {
    let state = application.read(cx);
    let notice = StripNotice::current(state)?;
    let colours = *state.appearance().colours();
    if state.has_icon_only_tab_bar() {
        return Some(only_the_icon(&notice, application, &colours));
    }
    Some(whole_strip(&notice, application, &colours))
}

fn only_the_icon(
    notice: &StripNotice,
    application: &Entity<Application>,
    colours: &WindowColours,
) -> AnyElement {
    let look = ToolLook {
        id: "strip-icon".into(),
        icon: notice.icon,
        label: notice.text.clone().into(),
    };
    let application = application.clone();
    div()
        .flex()
        .flex_none()
        .justify_center()
        .p(sized(NARROW_PADDING))
        .border_t_1()
        .border_color(colours.line)
        .bg(colours.strip)
        .child(
            tool_button(look, colours)
                .text_color(colours.accent)
                .on_click(move |_, _, cx| {
                    application.update(cx, Application::switch_tab_bar);
                }),
        )
        .into_any_element()
}

fn whole_strip(
    notice: &StripNotice,
    application: &Entity<Application>,
    colours: &WindowColours,
) -> AnyElement {
    let buttons = notice.buttons.iter().enumerate().map(|(position, button)| {
        let is_main = position == 0;
        let shape = match is_main {
            true => main_button(button.label, button.label, colours),
            false => text_button(button.label, button.label, colours),
        };
        answering(button.answer.clone(), shape, application)
    });
    let progress = notice
        .downloaded
        .map(|downloaded| progress_bar(downloaded, &notice.text, colours));
    div()
        .id("notice-strip")
        .debug_selector(|| "notice-strip".into())
        .role(Role::Status)
        .aria_label(notice.text.clone())
        .flex()
        .flex_none()
        .gap(sized(GAP))
        .p(sized(PADDING))
        .border_t_1()
        .border_color(colours.line)
        .bg(colours.strip)
        .text_size(sized(SMALL_TEXT_SIZE))
        .child(
            control_icon(notice.icon)
                .flex_none()
                .size(sized(ICON_SIZE))
                .text_color(colours.accent),
        )
        .child(
            div()
                .flex()
                .flex_1()
                .flex_col()
                .min_w_0()
                .gap(sized(GAP))
                .child(
                    div()
                        .debug_selector(|| "strip-text".into())
                        .child(notice.text.clone()),
                )
                .children(progress)
                .child(div().flex().flex_wrap().gap(sized(GAP)).children(buttons)),
        )
        .into_any_element()
}

fn answering(
    answer: StripAnswer,
    button: Stateful<Div>,
    application: &Entity<Application>,
) -> Stateful<Div> {
    let application = application.clone();
    button.on_click(move |_, _, cx: &mut App| {
        let answer = answer.clone();
        application.update(cx, |application, cx| application.answer_strip(answer, cx));
    })
}

fn progress_bar(downloaded: Percentage, name: &str, colours: &WindowColours) -> AnyElement {
    let percentage = f32::from(downloaded.value());
    div()
        .id("download-progress")
        .role(Role::ProgressIndicator)
        .aria_label(name.to_owned())
        .aria_numeric_value(f64::from(downloaded.value()))
        .h(sized(PROGRESS_HEIGHT))
        .rounded_full()
        .overflow_hidden()
        .bg(colours.raised)
        .child(
            div()
                .h_full()
                .w(relative(percentage / FULL_PERCENTAGE))
                .bg(colours.statuses.working),
        )
        .into_any_element()
}
