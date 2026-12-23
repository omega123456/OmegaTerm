use gpui::{
    AnyElement, Div, ElementId, FontWeight, InteractiveElement as _, IntoElement as _,
    ParentElement as _, Pixels, Stateful, StatefulInteractiveElement as _, Styled as _, div,
    prelude::FluentBuilder as _, px,
};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::actions::{PaneShortcut, run_in_pane};
use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::events::{ApplicationEvent, MenuKind, WantedMenu};
use crate::icons::ControlIcon;
use crate::tab_bar::dragging::{DraggedPane, preview_named};
use crate::window::controls::{
    KeepsPressFromRow as _, SMALL_TEXT_SIZE, SMALL_TOOL_SIZE, ToolLook, tool_button,
};
use crate::window::marks::{Mark, agent_mark};
use crate::window::title_line::{TitleLine, TitleLinePlace};

use super::pane_note::{pane_note, small_label};
use super::shown_tab::Drawing;

pub const HEADER_HEIGHT: f32 = 32.0;
const NARROWEST_WITH_BUTTONS: Pixels = px(280.0);
const GAP: f32 = 6.0;
const LEFT_PADDING: f32 = 8.0;
const RIGHT_PADDING: f32 = 4.0;
const MARK_SIZE: f32 = 14.0;
const AGENT_MARK_SIZE: f32 = 20.0;

struct HeaderTool {
    name: &'static str,
    icon: ControlIcon,
    action: ShortcutAction,
}

const HEADER_TOOLS: [HeaderTool; 3] = [
    HeaderTool {
        name: "Split right",
        icon: ControlIcon::SplitRight,
        action: ShortcutAction::SplitRight,
    },
    HeaderTool {
        name: "Split down",
        icon: ControlIcon::SplitDown,
        action: ShortcutAction::SplitDown,
    },
    HeaderTool {
        name: "Zoom",
        icon: ControlIcon::Zoom,
        action: ShortcutAction::Zoom,
    },
];

impl Drawing<'_, '_> {
    pub fn header(&self, pane: PaneId) -> Option<AnyElement> {
        let application = self.view.application.read(self.cx);
        let state = application.pane(pane)?;
        let colours = self.colours();
        let mark = Mark::of(state, application.arc_turn());
        let agent = state
            .agent
            .as_ref()
            .map(|report| agent_mark(&report.agent, AGENT_MARK_SIZE, &colours));
        let zoomed = self
            .shown
            .is_zoomed(pane)
            .then(|| small_label("Zoomed", &colours));
        let title = TitleLine {
            pane,
            place: TitleLinePlace::Header,
            title: state.title(),
            project: state.project.clone(),
            branch: state.branch.clone(),
        };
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
            .children(agent)
            .child(title.drawn(&colours).font_weight(title_weight))
            .children(pane_note(state, &colours))
            .children(zoomed)
            .children(self.header_tools(pane));
        Some(frame.child(self.more_button(pane)).into_any_element())
    }

    fn width_without_zoom(&self, pane: PaneId) -> Pixels {
        let application = self.view.application.read(self.cx);
        let drawn_width = self.shown.width_of(pane);
        application.app_zoom().length_without_zoom(drawn_width)
    }

    fn header_tools(&self, pane: PaneId) -> Vec<Stateful<Div>> {
        if self.width_without_zoom(pane) <= NARROWEST_WITH_BUTTONS {
            return Vec::new();
        }
        HEADER_TOOLS
            .iter()
            .map(|tool| self.header_tool(tool, pane))
            .collect()
    }

    fn header_tool(&self, tool: &HeaderTool, pane: PaneId) -> Stateful<Div> {
        let application = &self.view.application;
        let action = tool.action;
        let look = ToolLook {
            id: ElementId::NamedInteger(action.name().into(), pane.number()),
            icon: tool.icon,
            label: application.read(self.cx).label_with_keys(tool.name, action),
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
