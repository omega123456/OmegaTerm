use gpui::{
    Div, ElementId, FontWeight, InteractiveElement as _, ParentElement as _, Role, Stateful,
    StatefulInteractiveElement as _, Styled as _, div,
};
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::notices::{Notice, NoticeKind};

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::window::controls::{FocusOutline as _, SMALL_TEXT_SIZE};
use crate::window::marks::{Mark, agent_mark};
use crate::window::revealing::ScrollsIntoView as _;

use super::notice_list::{headline, place_and_time_text};

const GAP: f32 = 10.0;
const AGENT_MARK_SIZE: f32 = 24.0;
const STATUS_MARK_SIZE: f32 = 16.0;

pub(super) fn notice_button(
    name: &'static str,
    notice: &Notice,
    colours: &WindowColours,
) -> Stateful<Div> {
    let number = notice.pane.number();
    let title = headline(notice);
    let place = place_and_time_text(notice);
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
        .cursor_pointer()
        .focus_outline(colours)
        .scrolls_into_view()
        .child(agent_mark(&notice.agent, AGENT_MARK_SIZE, colours))
        .child(texts)
        .child(
            Mark::plain(status_behind(notice.kind))
                .drawn(colours)
                .size(sized(STATUS_MARK_SIZE)),
        )
}

const fn status_behind(kind: NoticeKind) -> AgentStatus {
    match kind {
        NoticeKind::NeedsYou => AgentStatus::NeedsYou,
        NoticeKind::Failed => AgentStatus::Failed,
        NoticeKind::Done => AgentStatus::Done,
        NoticeKind::MayBeWaiting => AgentStatus::MayBeWaiting,
    }
}
