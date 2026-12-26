use gpui::{
    AnyElement, Context, Div, FontWeight, Hsla, InteractiveElement as _, IntoElement as _,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, div,
    prelude::FluentBuilder as _,
};
use gpui_component::Sizable as _;
use gpui_component::input::Input;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::events::MenuKind;
use crate::application::open_list::OpenList;
use crate::application::state::Application;
use crate::background_agents::agent_group::counted_agents;
use crate::icons::ControlIcon;
use crate::window::controls::{
    ToolLook, ToolName, chevron, focus_outline, tool_button, tool_frame,
};

use super::{CORNER, NARROW_LIST_PADDING, TabBar};

const TOOLS_PADDING: f32 = 8.0;
const FIELD_HEIGHT: f32 = 28.0;
const FIELD_PADDING: f32 = 8.0;
const TEXT_SIZE: f32 = 13.0;
const ARROW_WIDTH: f32 = 16.0;
const COUNT_MARK_SIZE: f32 = 16.0;
const COUNT_MARK_PADDING: f32 = 4.0;
const COUNT_MARK_OVERLAP: f32 = 2.0;
const COUNT_MARK_TEXT: f32 = 11.0;

impl TabBar {
    pub(super) fn tools(&self, cx: &mut Context<Self>) -> AnyElement {
        let is_icon_only = self.is_icon_only(cx);
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(sized(NARROW_LIST_PADDING))
            .p(sized(TOOLS_PADDING))
            .when(is_icon_only, |tools| {
                tools.flex_col().px(sized(NARROW_LIST_PADDING))
            })
            .when(!is_icon_only, |tools| tools.child(self.filter_field(cx)))
            .child(self.bell(cx))
            .child(self.agent_overview(cx))
            .child(self.new_tab_buttons(cx))
            .into_any_element()
    }

    fn filter_field(&self, cx: &Context<Self>) -> AnyElement {
        let colours = self.colours(cx);
        div()
            .flex_1()
            .min_w_0()
            .h(sized(FIELD_HEIGHT))
            .rounded(sized(CORNER))
            .border_1()
            .border_color(colours.line)
            .when(self.is_filter_focused, |field| {
                field.shadow(focus_outline(&colours))
            })
            .child(
                Input::new(&self.filter)
                    .aria_label("Filter tabs")
                    .appearance(false)
                    .h_full()
                    .px(sized(FIELD_PADDING))
                    .small()
                    .text_size(sized(TEXT_SIZE)),
            )
            .into_any_element()
    }

    fn bell(&self, cx: &mut Context<Self>) -> AnyElement {
        let application = self.application.read(cx);
        let unread = application.notices().unread_count();
        let agents = application.agent_offers();
        let waiting = agents.waiting_count();
        let look = ToolLook {
            id: "notifications".into(),
            icon: ControlIcon::Bell,
            label: application
                .label_with_keys(&bell_name(unread, waiting), ShortcutAction::Notifications),
        };
        let colours = application.appearance().colours();
        let unread_mark = (unread > 0).then(|| {
            count_mark(unread, CountLook::new(true, colours)).top(sized(-COUNT_MARK_OVERLAP))
        });
        let waiting_mark = (waiting > 0).then(|| {
            let look = CountLook::new(agents.has_unseen(), colours);
            count_mark(waiting, look)
                .debug_selector(|| "agents-under-the-bell".into())
                .bottom(sized(-COUNT_MARK_OVERLAP))
        });
        tool_button(look, colours)
            .relative()
            .children(unread_mark)
            .children(waiting_mark)
            .on_click(cx.listener(|tab_bar, _, _, cx| {
                tab_bar.update_application(cx, Application::switch_notice_list);
            }))
            .into_any_element()
    }

    fn agent_overview(&self, cx: &mut Context<Self>) -> AnyElement {
        let application = self.application.read(cx);
        let open = application.open_list() == Some(OpenList::Agents);
        let look = ToolLook {
            id: "agent-overview".into(),
            icon: ControlIcon::Robot,
            label: application.label_with_keys("Agents", ShortcutAction::AgentOverview),
        };
        tool_button(look, application.appearance().colours())
            .aria_expanded(open)
            .on_click(cx.listener(|tab_bar, _, _, cx| {
                tab_bar.update_application(cx, Application::switch_agent_overview);
            }))
            .into_any_element()
    }

    fn new_tab_buttons(&self, cx: &mut Context<Self>) -> AnyElement {
        let application = self.application.read(cx);
        let colours = *application.appearance().colours();
        let plus = ToolLook {
            id: "new-terminal".into(),
            icon: ControlIcon::Plus,
            label: application.label_with_keys("New terminal", ShortcutAction::NewTerminal),
        };
        let arrow = ToolName {
            id: "new-tab-menu".into(),
            label: "Choose a shell, worktree or group".into(),
        };
        let open_menu = self.opens_menu(MenuKind::NewTab);
        div()
            .flex()
            .flex_none()
            .child(
                tool_button(plus, &colours)
                    .rounded_r_none()
                    .on_click(cx.listener(|tab_bar, _, _, cx| {
                        tab_bar.update_application(cx, Application::open_default_tab);
                    })),
            )
            .child(
                tool_frame(arrow, &colours)
                    .w(sized(ARROW_WIDTH))
                    .p_0()
                    .rounded_l_none()
                    .child(chevron(true))
                    .on_click(move |event, _, cx| open_menu(event.position(), cx)),
            )
            .into_any_element()
    }
}

fn bell_name(unread: usize, waiting: usize) -> String {
    let unread = (unread > 0).then(|| format!("{unread} unread"));
    let waiting = (waiting > 0).then(|| format!("{} waiting to open", counted_agents(waiting)));
    let parts: Vec<String> = ["Notifications".into()]
        .into_iter()
        .chain(unread)
        .chain(waiting)
        .collect();
    parts.join(", ")
}

struct CountLook {
    fill: Hsla,
    text: Hsla,
    edge: Hsla,
}

impl CountLook {
    const fn new(is_new: bool, colours: &WindowColours) -> Self {
        match is_new {
            true => Self {
                fill: colours.accent,
                text: colours.terminal,
                edge: colours.accent,
            },
            false => Self {
                fill: colours.raised,
                text: colours.ink,
                edge: colours.controls.edge,
            },
        }
    }
}

fn count_mark(count: usize, look: CountLook) -> Div {
    div()
        .absolute()
        .right(sized(-COUNT_MARK_OVERLAP))
        .flex()
        .items_center()
        .justify_center()
        .min_w(sized(COUNT_MARK_SIZE))
        .h(sized(COUNT_MARK_SIZE))
        .px(sized(COUNT_MARK_PADDING))
        .rounded_full()
        .border_1()
        .border_color(look.edge)
        .bg(look.fill)
        .text_color(look.text)
        .text_size(sized(COUNT_MARK_TEXT))
        .font_weight(FontWeight::BOLD)
        .child(count.to_string())
}
