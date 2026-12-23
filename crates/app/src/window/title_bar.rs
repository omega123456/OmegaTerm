use gpui::{
    AnyElement, Context, Entity, FontWeight, InteractiveElement as _, IntoElement as _,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, div,
};
use gpui_component::TitleBar;
use omegaterm_engine::contract::layout::Tab;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::actions::run_shortcut;
use crate::app_zoom::sized;
use crate::application::state::Application;
use crate::icons::ControlIcon;
use crate::panes::pane_note::pane_note;

use super::controls::{ToolLook, tool_button};
use super::whole_name::name_told_whole_when_cut;

pub const TITLE_BAR_HEIGHT: f32 = 40.0;
const GAP: f32 = 4.0;
const NOTE_GAP: f32 = 8.0;
const SIDE_PADDING: f32 = 12.0;
const BACKGROUND_OPACITY: f32 = 0.6;

struct TitleBarTool {
    icon: ControlIcon,
    label: &'static str,
    action: ShortcutAction,
}

const SIDEBAR: TitleBarTool = TitleBarTool {
    icon: ControlIcon::Sidebar,
    label: "Shrink or open the tab bar",
    action: ShortcutAction::Sidebar,
};
const SPLIT_RIGHT: TitleBarTool = TitleBarTool {
    icon: ControlIcon::SplitRight,
    label: "Split right",
    action: ShortcutAction::SplitRight,
};
const SPLIT_DOWN: TitleBarTool = TitleBarTool {
    icon: ControlIcon::SplitDown,
    label: "Split down",
    action: ShortcutAction::SplitDown,
};
const SETTINGS: TitleBarTool = TitleBarTool {
    icon: ControlIcon::Sliders,
    label: "Settings",
    action: ShortcutAction::Settings,
};

pub fn title_bar<View: 'static>(
    application: &Entity<Application>,
    is_app_in_front: bool,
    cx: &Context<View>,
) -> AnyElement {
    let state = application.read(cx);
    let colours = *state.appearance().colours();
    let opacity = match is_app_in_front {
        true => 1.0,
        false => BACKGROUND_OPACITY,
    };
    let title = state.workspace().active_tab().map(|tab| title(tab, state));
    let content = div()
        .flex()
        .flex_1()
        .min_w_0()
        .items_center()
        .gap(sized(GAP))
        .pr(sized(SIDE_PADDING))
        .opacity(opacity)
        .child(tool(&SIDEBAR, application, cx))
        .child(
            div()
                .flex()
                .flex_1()
                .w_0()
                .min_w_0()
                .items_center()
                .justify_center()
                .gap(sized(NOTE_GAP))
                .font_weight(FontWeight::MEDIUM)
                .text_color(colours.quiet)
                .children(title),
        )
        .child(tool(&SPLIT_RIGHT, application, cx))
        .child(tool(&SPLIT_DOWN, application, cx))
        .child(tool(&SETTINGS, application, cx));
    TitleBar::new()
        .h(sized(TITLE_BAR_HEIGHT))
        .bg(colours.see_through.tab_bar)
        .border_color(colours.line)
        .child(content)
        .into_any_element()
}

fn title(tab: &Tab, application: &Application) -> AnyElement {
    let single_pane = Some(tab)
        .filter(|tab| !tab.splits.has_several_panes())
        .and_then(|tab| application.pane(tab.focused_pane));
    let note = single_pane.and_then(|pane| pane_note(pane, application.appearance().colours()));
    div()
        .flex()
        .min_w_0()
        .items_center()
        .gap(sized(NOTE_GAP))
        .child(name_told_whole_when_cut(tab.name.clone()).min_w_0())
        .children(note)
        .into_any_element()
}

fn tool<View: 'static>(
    tool: &TitleBarTool,
    application: &Entity<Application>,
    cx: &Context<View>,
) -> AnyElement {
    let state = application.read(cx);
    let action = tool.action;
    let look = ToolLook {
        id: action.name().into(),
        icon: tool.icon,
        label: state.label_with_keys(tool.label, action),
    };
    let application = application.clone();
    tool_button(look, state.appearance().colours())
        .occlude()
        .on_click(move |_, _, cx| {
            application.update(cx, |application, cx| run_shortcut(application, action, cx));
        })
        .into_any_element()
}
