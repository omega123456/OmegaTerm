use gpui::{
    Div, ElementId, FontWeight, InteractiveElement as _, ParentElement as _, Role, Stateful,
    StatefulInteractiveElement as _, Styled as _, div,
};
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::layout::TabIcon;
use omegaterm_engine::contract::notices::NoticeKind;

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::icons::tab_icon;
use crate::window::controls::{FocusOutline as _, SMALL_TEXT_SIZE};
use crate::window::marks::{Mark, agent_mark};
use crate::window::revealing::ScrollsIntoView as _;

use super::shown_notice::{NoticeSubject, ShownNotice};

const GAP: f32 = 10.0;
const SUBJECT_MARK_SIZE: f32 = 24.0;
const COMMAND_ICON_SIZE: f32 = 20.0;
const STATUS_MARK_SIZE: f32 = 16.0;

pub(super) fn notice_button(
    name: &'static str,
    notice: &ShownNotice,
    colours: &WindowColours,
) -> Stateful<Div> {
    let number = notice.pane.number();
    let title = notice.headline();
    let place = notice.place_and_time_text();
    let weight = match notice.is_read {
        true => FontWeight::MEDIUM,
        false => FontWeight::BOLD,
    };
    let texts = div()
        .flex()
        .flex_1()
        .flex_col()
        .min_w_0()
        .child(div().font_weight(weight).child(title.clone()))
        .child(
            div()
                .truncate()
                .text_size(sized(SMALL_TEXT_SIZE))
                .text_color(colours.quiet)
                .child(place.clone()),
        );
    div()
        .id(ElementId::NamedInteger(name.into(), number))
        .debug_selector(move || format!("{name}-{number}"))
        .focusable()
        .tab_stop(true)
        .role(Role::Button)
        .aria_label(format!("{title}, {place}"))
        .flex()
        .items_center()
        .gap(sized(GAP))
        .focus_outline(colours)
        .scrolls_into_view()
        .child(subject_mark(&notice.subject, colours))
        .child(texts)
        .child(
            Mark::plain(status_behind(notice.kind))
                .drawn(colours)
                .size(sized(STATUS_MARK_SIZE)),
        )
}

fn subject_mark(subject: &NoticeSubject, colours: &WindowColours) -> Div {
    match subject {
        NoticeSubject::Agent(agent) => agent_mark(agent, SUBJECT_MARK_SIZE, colours),
        NoticeSubject::Command(_) => command_mark(colours),
    }
}

fn command_mark(colours: &WindowColours) -> Div {
    let icon = tab_icon(TabIcon::Prompt)
        .size(sized(COMMAND_ICON_SIZE))
        .text_color(colours.quiet);
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(sized(SUBJECT_MARK_SIZE))
        .child(icon)
}

const fn status_behind(kind: NoticeKind) -> AgentStatus {
    match kind {
        NoticeKind::NeedsYou => AgentStatus::NeedsYou,
        NoticeKind::Failed => AgentStatus::Failed,
        NoticeKind::Done => AgentStatus::Done,
        NoticeKind::MayBeWaiting => AgentStatus::MayBeWaiting,
    }
}
