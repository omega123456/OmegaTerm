use gpui::{
    AnyElement, Context, Div, Entity, FontWeight, InteractiveElement as _, IntoElement as _,
    ParentElement as _, Stateful, StatefulInteractiveElement as _, Styled as _, div,
};
use gpui_component::TitleBar;
use omegaterm_engine::contract::layout::Tab;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::actions::run_shortcut;
use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::pane_state::PaneState;
use crate::application::server_splits::ActionName;
use crate::application::state::Application;
use crate::application::whereabouts::Whereabouts;
use crate::icons::ControlIcon;
use crate::panes::pane_note::pane_note;

use super::controls::{SMALL_TEXT_SIZE, ToolLook, tool_button};
use super::picture::Picture;
use super::whole_name::{name_told_whole_when_cut, with_tooltip};

pub const TITLE_BAR_HEIGHT: f32 = 40.0;
const GAP: f32 = 4.0;
const NOTE_GAP: f32 = 8.0;
const SIDE_PADDING: f32 = 12.0;
const BACKGROUND_OPACITY: f32 = 0.6;

struct TitleBarTool {
    icon: ControlIcon,
    name: ActionName,
}

const SIDEBAR: TitleBarTool = TitleBarTool {
    icon: ControlIcon::Sidebar,
    name: ActionName {
        usual: "Shrink or open the tab bar",
        action: ShortcutAction::Sidebar,
    },
};
const LAYOUTS: TitleBarTool = TitleBarTool {
    icon: ControlIcon::Layouts,
    name: ActionName {
        usual: "Layouts",
        action: ShortcutAction::ShowLayouts,
    },
};
const SNAPSHOTS: TitleBarTool = TitleBarTool {
    icon: ControlIcon::Snapshots,
    name: ActionName {
        usual: "Snapshots",
        action: ShortcutAction::ShowSnapshots,
    },
};
const SPLIT_RIGHT: TitleBarTool = TitleBarTool {
    icon: ControlIcon::SplitRight,
    name: ActionName {
        usual: "Split right",
        action: ShortcutAction::SplitRight,
    },
};
const SPLIT_DOWN: TitleBarTool = TitleBarTool {
    icon: ControlIcon::SplitDown,
    name: ActionName {
        usual: "Split down",
        action: ShortcutAction::SplitDown,
    },
};
const SETTINGS: TitleBarTool = TitleBarTool {
    icon: ControlIcon::Sliders,
    name: ActionName {
        usual: "Settings",
        action: ShortcutAction::Settings,
    },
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
        .child(tool(&LAYOUTS, application, cx))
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
        .child(tool(&SNAPSHOTS, application, cx))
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
    let colours = application.appearance().colours();
    let note = single_pane.and_then(|pane| pane_note(pane, colours));
    let pane_elsewhere = single_pane.filter(|pane| Whereabouts::of(pane).is_elsewhere());
    let place = pane_elsewhere
        .map(Whereabouts::of)
        .filter(|whereabouts| !whereabouts.is_told_by(&tab.name))
        .map(|whereabouts| place_name(&whereabouts));
    div()
        .flex()
        .min_w_0()
        .items_center()
        .gap(sized(NOTE_GAP))
        .children(pane_elsewhere.map(|pane| title_picture(pane, colours)))
        .child(name_told_whole_when_cut(tab.name.clone()).min_w_0())
        .children(place)
        .children(note)
        .into_any_element()
}

fn title_picture(pane: &PaneState, colours: &WindowColours) -> Stateful<Div> {
    let picture = Picture::of_pane(pane)
        .in_pane_slot(colours)
        .id("title-picture")
        .debug_selector(|| "title-picture".into());
    with_tooltip(picture, Whereabouts::of(pane).full_name())
}

fn place_name(whereabouts: &Whereabouts) -> Div {
    name_told_whole_when_cut(whereabouts.own_name())
        .debug_selector(|| "title-place".into())
        .min_w_0()
        .text_size(sized(SMALL_TEXT_SIZE))
}

fn tool<View: 'static>(
    tool: &TitleBarTool,
    application: &Entity<Application>,
    cx: &Context<View>,
) -> AnyElement {
    let state = application.read(cx);
    let action = tool.name.action;
    let focused_pane = state.workspace().focused_pane().map(|pane| pane.id);
    let name = state.shown_name(tool.name, focused_pane);
    let look = ToolLook {
        id: action.name().into(),
        icon: tool.icon,
        label: state.label_with_keys(&name, action),
    };
    let application = application.clone();
    tool_button(look, state.appearance().colours())
        .occlude()
        .on_click(move |_, _, cx| {
            application.update(cx, |application, cx| run_shortcut(application, action, cx));
        })
        .into_any_element()
}
