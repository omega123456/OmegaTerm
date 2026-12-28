use gpui::{
    AnyElement, Div, FontWeight, Hsla, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, Stateful, Styled as _, div, prelude::FluentBuilder as _, rgb,
};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::project_commands::{SourceNotice, SourceNoticeKind};

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::state::Application;
use crate::window::controls::SMALL_TEXT_SIZE;
use crate::window::search_popup::{
    CloseAction, CloseKeycap, EmptyMessage, EmptyPadding, PopupNames, PopupPlace,
};

use super::sections::Heading;
use super::vacancy::Vacancy;

pub(super) const SEARCH_LABEL: &str = "Find a pane, action or command";
pub(super) const LIST_MAX_HEIGHT: f32 = 310.0;
pub(super) const NAMES: PopupNames = PopupNames {
    list: "command-palette-list",
    surroundings: "around-command-palette-list",
    label: "Command palette",
};
pub(super) const PLACE: PopupPlace = PopupPlace {
    width: 600.0,
    top_offset: 48.0,
};

const GROUP_TOP_PADDING: f32 = 8.0;
const GROUP_BOTTOM_PADDING: f32 = 4.0;
const GROUP_SIDE_PADDING: f32 = 10.0;
const GROUP_GAP: f32 = 10.0;

const NOTE_SIDE_PADDING: f32 = 10.0;
const NOTE_TOP_PADDING: f32 = 4.0;
const NOTE_BOTTOM_PADDING: f32 = 6.0;

const EMPTY_PADDING: EmptyPadding = EmptyPadding {
    side: 18.0,
    top: 28.0,
};

#[derive(Clone)]
pub(super) struct PaletteStyle {
    pub colours: WindowColours,
    pub mono_font: SharedString,
    pub command_colour: Hsla,
}

impl PaletteStyle {
    pub fn of(application: &Application) -> Self {
        let colours = *application.appearance().colours();
        let command = application
            .appearance()
            .palette()
            .colour(ColourRole::FishColorCommand);
        Self {
            colours,
            mono_font: application.settings().look.font_family.clone().into(),
            command_colour: rgb(command.to_hex()).into(),
        }
    }
}

pub(super) fn close_keycap(close: CloseAction, colours: &WindowColours) -> Stateful<Div> {
    let keycap = CloseKeycap {
        id: "close-command-palette",
        label: "Close command palette",
        close,
    };
    keycap.drawn(colours).tab_stop(false)
}

pub(super) fn group_header(heading: &Heading, colours: &WindowColours) -> AnyElement {
    let detail = heading.detail.clone();
    let selector = format!("palette-heading-{}", heading.title);
    div()
        .debug_selector(move || selector)
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap(sized(GROUP_GAP))
        .px(sized(GROUP_SIDE_PADDING))
        .pt(sized(GROUP_TOP_PADDING))
        .pb(sized(GROUP_BOTTOM_PADDING))
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colours.quiet)
        .child(
            div()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(colours.ink)
                .child(heading.title.clone()),
        )
        .when(!detail.is_empty(), |header| {
            header.child(div().flex_none().child(detail))
        })
        .into_any_element()
}

pub(super) fn notice_line(notice: &SourceNotice, colours: &WindowColours) -> AnyElement {
    let text_colour = match notice.kind {
        SourceNoticeKind::Unreadable => colours.statuses.failed,
        SourceNoticeKind::Partial => colours.statuses.needs_you,
    };
    div()
        .px(sized(NOTE_SIDE_PADDING))
        .pt(sized(NOTE_TOP_PADDING))
        .pb(sized(NOTE_BOTTOM_PADDING))
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(text_colour)
        .child(notice.message.clone())
        .into_any_element()
}

pub(super) fn vacancy_message(vacancy: &Vacancy, colours: &WindowColours) -> AnyElement {
    let message = EmptyMessage {
        id: "command-palette-empty",
        title: vacancy.title().into(),
        note: vacancy.note().into(),
        padding: EMPTY_PADDING,
    };
    message.drawn(colours).into_any_element()
}
