use gpui::{Div, ParentElement as _, Styled as _, div, prelude::FluentBuilder as _};
use omegaterm_engine::contract::background_agents::AgentPlace;
use omegaterm_engine::workspace::agent_places::AgentPreview;

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::stored_layouts::small_picture::{AddedPanes, PanesPicture};

const WIDTH: f32 = 50.0;
const HEIGHT: f32 = 34.0;
const CORNER: f32 = 4.0;
const ROOM_FOR_CORNERS: f32 = 1.0;
const TAB_BAR_WIDTH: f32 = 12.0;
const TAB_BAR_PADDING: f32 = 2.0;
const TAB_LINE_HEIGHT: f32 = 3.0;
const TEXT_SIZE: f32 = 11.0;
const PANE_STRENGTH: f32 = 0.32;
const NO_ROOM: [&str; 2] = ["No", "room"];

pub fn picture_of_place(
    place: AgentPlace,
    preview: Option<&AgentPreview>,
    colours: &WindowColours,
) -> Div {
    let frame = div()
        .flex()
        .flex_none()
        .w(sized(WIDTH))
        .h(sized(HEIGHT))
        .overflow_hidden()
        .rounded(sized(CORNER))
        .border_1()
        .border_color(colours.controls.edge);
    let Some(preview) = preview else {
        return frame
            .border_dashed()
            .flex_col()
            .items_center()
            .justify_center()
            .line_height(sized(TEXT_SIZE))
            .text_size(sized(TEXT_SIZE))
            .text_color(colours.quiet)
            .children(NO_ROOM);
    };
    let picture = PanesPicture {
        fill: colours.quiet.opacity(PANE_STRENGTH),
        line: colours.terminal,
        added: AddedPanes {
            panes: &preview.added,
            fill: colours.accent,
        },
    };
    frame
        .bg(colours.terminal)
        .when(place == AgentPlace::NewTab, |frame| {
            frame.child(tab_bar_with_new_tab(colours))
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .p(sized(ROOM_FOR_CORNERS))
                .child(picture.of(&preview.splits)),
        )
}

fn tab_bar_with_new_tab(colours: &WindowColours) -> Div {
    let line = |colour| div().flex_none().h(sized(TAB_LINE_HEIGHT)).bg(colour);
    div()
        .flex()
        .flex_none()
        .flex_col()
        .gap(sized(TAB_LINE_HEIGHT))
        .w(sized(TAB_BAR_WIDTH))
        .p(sized(TAB_BAR_PADDING))
        .bg(colours.tab_bar)
        .child(line(colours.quiet))
        .child(line(colours.accent))
}
