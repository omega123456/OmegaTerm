use gpui::{
    AnyElement, AppContext as _, Context, ElementId, FontWeight, InteractiveElement as _,
    IntoElement as _, ParentElement as _, Pixels, StatefulInteractiveElement as _, Styled as _,
    div, px,
};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::actions::run_shortcut;
use crate::appearance::WindowColours;
use crate::application::events::{ApplicationEvent, MenuKind, WantedMenu};
use crate::icons::ControlIcon;
use crate::tab_bar::dragging::{DragPreview, DraggedPane};
use crate::window::controls::{SMALL_TEXT_SIZE, SMALL_TOOL_SIZE, ToolLook, tool_button};
use crate::window::marks::{Mark, agent_mark};

use super::pane_note::{pane_note, small_label};
use super::split_view::SplitView;

pub const HEADER_HEIGHT: f32 = 32.0;
const NARROWEST_WITH_BUTTONS: Pixels = px(280.0);
const GAP: f32 = 6.0;
const LEFT_PADDING: f32 = 8.0;
const RIGHT_PADDING: f32 = 4.0;
const MARK_SIZE: f32 = 14.0;
const AGENT_MARK_SIZE: f32 = 20.0;

pub struct HeaderPlace {
    pub pane: PaneId,
    pub width: Pixels,
    pub is_zoomed: bool,
}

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

impl SplitView {
    pub(super) fn header(
        &self,
        place: &HeaderPlace,
        colours: &WindowColours,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let application = self.application.read(cx);
        let state = application.pane(place.pane)?;
        let mark = Mark::of(state, application.arc_turn());
        let agent = state
            .agent
            .as_ref()
            .map(|report| agent_mark(&report.agent, AGENT_MARK_SIZE, colours));
        let title = state.title();
        let note = pane_note(state, colours);
        let zoomed = place.is_zoomed.then(|| small_label("Zoomed", colours));
        let has_room_for_buttons = place.width > NARROWEST_WITH_BUTTONS;
        let tools = HEADER_TOOLS
            .iter()
            .filter(|_| has_room_for_buttons)
            .map(|tool| self.header_tool(tool, place.pane, cx))
            .collect::<Vec<_>>();
        let dragged_name = title.clone();
        let preview_colours = *colours;
        let header = div()
            .id(ElementId::NamedInteger(
                "pane-header".into(),
                place.pane.number(),
            ))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(GAP))
            .h(px(HEADER_HEIGHT))
            .pl(px(LEFT_PADDING))
            .pr(px(RIGHT_PADDING))
            .border_b_1()
            .border_color(colours.line)
            .bg(colours.see_through.tab_bar)
            .text_size(px(SMALL_TEXT_SIZE))
            .text_color(colours.ink)
            .cursor_grab()
            .on_drag(DraggedPane(place.pane), move |_, _, _, cx| {
                let name = dragged_name.clone().into();
                cx.new(|_| DragPreview {
                    name,
                    colours: preview_colours,
                })
            })
            .child(mark.drawn(colours).size(px(MARK_SIZE)))
            .children(agent)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(title),
            )
            .children(note)
            .children(zoomed)
            .children(tools)
            .child(self.more_button(place.pane, cx));
        Some(header.into_any_element())
    }

    fn header_tool(&self, tool: &HeaderTool, pane: PaneId, cx: &mut Context<Self>) -> AnyElement {
        let application = self.application.read(cx);
        let action = tool.action;
        let look = ToolLook {
            id: ElementId::NamedInteger(action.name().into(), pane.number()),
            icon: tool.icon,
            label: application.label_with_keys(tool.name, action),
        };
        tool_button(look, application.appearance().colours())
            .size(px(SMALL_TOOL_SIZE))
            .on_click(cx.listener(move |view, _, _, cx| {
                view.application.update(cx, |application, cx| {
                    application.focus_pane(pane, cx);
                    run_shortcut(application, action, cx);
                });
            }))
            .into_any_element()
    }

    fn more_button(&self, pane: PaneId, cx: &mut Context<Self>) -> AnyElement {
        let look = ToolLook {
            id: ElementId::NamedInteger("pane-more".into(), pane.number()),
            icon: ControlIcon::More,
            label: "More for this pane".into(),
        };
        let colours = *self.application.read(cx).appearance().colours();
        tool_button(look, &colours)
            .size(px(SMALL_TOOL_SIZE))
            .on_click(cx.listener(move |view, event: &gpui::ClickEvent, _, cx| {
                let wanted = WantedMenu {
                    kind: MenuKind::Pane(pane),
                    position: event.position(),
                };
                view.application
                    .update(cx, |_, cx| cx.emit(ApplicationEvent::MenuWanted(wanted)));
            }))
            .into_any_element()
    }
}
