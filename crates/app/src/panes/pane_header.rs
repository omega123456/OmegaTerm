use gpui::{
    AnyElement, Div, ElementId, FontWeight, InteractiveElement as _, IntoElement as _,
    ParentElement as _, Pixels, Stateful, StatefulInteractiveElement as _, Styled as _, div,
    prelude::FluentBuilder as _,
};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::actions::{PaneShortcut, run_in_pane};
use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::events::{ApplicationEvent, MenuKind, WantedMenu};
use crate::application::pane_state::PaneState;
use crate::application::server_splits::ActionName;
use crate::application::whereabouts::Whereabouts;
use crate::icons::ControlIcon;
use crate::tab_bar::dragging::{DraggedPane, preview_named};
use crate::window::controls::{
    KeepsPressFromRow as _, SMALL_TEXT_SIZE, SMALL_TOOL_SIZE, ToolLook, tool_button,
};
use crate::window::marks::Mark;
use crate::window::picture::Picture;
use crate::window::title_line::{TitleLine, TitleLinePlace};
use crate::window::whole_name::with_tooltip;

use super::header_room::{HeaderContent, has_room_for_picture};
use super::pane_note::{pane_note, room_for_note, small_label, width_of_label};
use super::shown_tab::Drawing;

pub const HEADER_HEIGHT: f32 = 32.0;
pub(super) const GAP: f32 = 6.0;
pub(super) const LEFT_PADDING: f32 = 8.0;
pub(super) const RIGHT_PADDING: f32 = 4.0;
pub(super) const MARK_SIZE: f32 = 14.0;
const ZOOMED: &str = "Zoomed";

pub(super) struct HeaderTool {
    name: ActionName,
    icon: ControlIcon,
}

pub(super) const HEADER_TOOLS: [HeaderTool; 3] = [
    HeaderTool {
        name: ActionName {
            usual: "Split right",
            action: ShortcutAction::SplitRight,
        },
        icon: ControlIcon::SplitRight,
    },
    HeaderTool {
        name: ActionName {
            usual: "Split down",
            action: ShortcutAction::SplitDown,
        },
        icon: ControlIcon::SplitDown,
    },
    HeaderTool {
        name: ActionName {
            usual: "Zoom",
            action: ShortcutAction::Zoom,
        },
        icon: ControlIcon::Zoom,
    },
];

struct HeaderNote {
    note: AnyElement,
    width: Pixels,
}

impl HeaderNote {
    fn drawn(self) -> Div {
        div()
            .flex_basis(self.width)
            .flex_grow(0.0)
            .flex_shrink(1.0)
            .truncate()
            .text_right()
            .child(self.note)
    }
}

impl Drawing<'_, '_> {
    pub fn header(&self, pane: PaneId) -> Option<AnyElement> {
        let application = self.view.application.read(self.cx);
        let state = application.pane(pane)?;
        let colours = self.colours();
        let mark = Mark::of(state, application.arc_turn());
        let pane_width = self.shown.width_of(pane);
        let picture = has_room_for_picture(pane_width, self.window)
            .then(|| header_picture(pane, state, &colours));
        let notes = self.notes(state, self.shown.is_zoomed(pane));
        let whole_title = title_line(pane, state);
        let content = HeaderContent {
            title_line: &whole_title,
            note_widths: notes.iter().map(|note| note.width).collect(),
        };
        let shows_tools = content.leaves_room_for_tools(pane_width, self.window);
        let title = match shows_tools {
            true => whole_title,
            false => whole_title.without_branch(),
        };
        let tools = shows_tools.then(|| self.header_tools(pane));
        let focus_mark = self.shown.focus_mark(pane);
        let title_weight = match focus_mark {
            Some(_) => FontWeight::SEMIBOLD,
            None => FontWeight::MEDIUM,
        };
        let frame = header_frame(pane, &colours)
            .when_some(focus_mark, |header, focus_mark| {
                header
                    .bg(colours.see_through.raised)
                    .child(focus_mark.drawn(pane, &colours))
            })
            .on_drag(DraggedPane(pane), preview_named(state.title(), colours))
            .child(mark.drawn(&colours).size(sized(MARK_SIZE)))
            .children(picture)
            .child(title.drawn(&colours).font_weight(title_weight))
            .children(notes.into_iter().map(HeaderNote::drawn))
            .children(tools.into_iter().flatten());
        Some(frame.child(self.more_button(pane)).into_any_element())
    }

    fn notes(&self, state: &PaneState, is_zoomed: bool) -> Vec<HeaderNote> {
        let colours = self.colours();
        let about_the_pane = pane_note(state, &colours)
            .zip(room_for_note(state, self.window))
            .map(|(note, width)| HeaderNote { note, width });
        let about_the_zoom = is_zoomed.then(|| HeaderNote {
            note: small_label(ZOOMED, &colours).into_any_element(),
            width: width_of_label(ZOOMED, self.window),
        });
        about_the_pane.into_iter().chain(about_the_zoom).collect()
    }

    fn header_tools(&self, pane: PaneId) -> [Stateful<Div>; HEADER_TOOLS.len()] {
        HEADER_TOOLS.map(|tool| self.header_tool(&tool, pane))
    }

    fn header_tool(&self, tool: &HeaderTool, pane: PaneId) -> Stateful<Div> {
        let application = &self.view.application;
        let state = application.read(self.cx);
        let action = tool.name.action;
        let name = state.shown_name(tool.name, Some(pane));
        let look = ToolLook {
            id: ElementId::NamedInteger(action.name().into(), pane.number()),
            icon: tool.icon,
            label: state.label_with_keys(&name, action),
        };
        let application = application.clone();
        let wanted = PaneShortcut { pane, action };
        tool_button(look, &self.colours())
            .size(sized(SMALL_TOOL_SIZE))
            .keeps_press_from_row()
            .on_click(move |_, _, cx| {
                application.update(cx, |application, cx| run_in_pane(application, wanted, cx));
            })
    }

    fn more_button(&self, pane: PaneId) -> Stateful<Div> {
        let look = ToolLook {
            id: ElementId::NamedInteger("pane-more".into(), pane.number()),
            icon: ControlIcon::More,
            label: "More for this pane".into(),
        };
        let application = self.view.application.clone();
        tool_button(look, &self.colours())
            .size(sized(SMALL_TOOL_SIZE))
            .keeps_press_from_row()
            .on_click(move |event, _, cx| {
                let wanted = WantedMenu {
                    kind: MenuKind::Pane(pane),
                    position: event.position(),
                };
                application.update(cx, |_, cx| cx.emit(ApplicationEvent::MenuWanted(wanted)));
            })
    }
}

fn title_line(pane: PaneId, state: &PaneState) -> TitleLine {
    TitleLine {
        pane,
        place: TitleLinePlace::Header,
        text: state.text_in_a_header(),
    }
}

fn header_picture(pane: PaneId, state: &PaneState, colours: &WindowColours) -> Stateful<Div> {
    let picture = Picture::of_pane(state)
        .in_pane_slot(colours)
        .id(ElementId::NamedInteger(
            "header-picture".into(),
            pane.number(),
        ))
        .debug_selector(move || format!("header-picture-{}", pane.number()));
    with_tooltip(picture, Whereabouts::of(state).full_name())
}

fn header_frame(pane: PaneId, colours: &WindowColours) -> Stateful<Div> {
    div()
        .id(ElementId::NamedInteger("pane-header".into(), pane.number()))
        .debug_selector(move || format!("pane-header-{}", pane.number()))
        .flex()
        .flex_none()
        .items_center()
        .gap(sized(GAP))
        .h(sized(HEADER_HEIGHT))
        .pl(sized(LEFT_PADDING))
        .pr(sized(RIGHT_PADDING))
        .border_b_1()
        .border_color(colours.line)
        .bg(colours.see_through.tab_bar)
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colours.ink)
        .cursor_grab()
}
