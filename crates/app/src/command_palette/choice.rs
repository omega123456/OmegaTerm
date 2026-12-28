use gpui::Keystroke;
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::workspace::split_tree::Edge;

use crate::application::project_commands::ProjectCommandSpot;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Choice {
    Usual,
    NewTab,
    SplitRight,
    SplitDown,
}

impl Choice {
    pub fn of_enter(keys: &Keystroke, platform: Platform) -> Option<Self> {
        if is_new_tab_enter(keys, platform) {
            return Some(Self::NewTab);
        }
        (!keys.modifiers.modified()).then_some(Self::Usual)
    }

    pub const fn of_shortcut(action: ShortcutAction) -> Option<Self> {
        match action {
            ShortcutAction::SplitRight => Some(Self::SplitRight),
            ShortcutAction::SplitDown => Some(Self::SplitDown),
            _ => None,
        }
    }

    pub const fn spot_of_a_new_pane(self) -> Option<ProjectCommandSpot> {
        match self {
            Self::Usual => None,
            Self::NewTab => Some(ProjectCommandSpot::NewTab),
            Self::SplitRight => Some(ProjectCommandSpot::Split(Edge::Right)),
            Self::SplitDown => Some(ProjectCommandSpot::Split(Edge::Bottom)),
        }
    }
}

fn is_new_tab_enter(keys: &Keystroke, platform: Platform) -> bool {
    let modifiers = keys.modifiers;
    let has_extra = modifiers.shift || modifiers.alt || modifiers.function;
    if has_extra {
        return false;
    }
    match platform {
        Platform::Mac => modifiers.platform && !modifiers.control,
        Platform::Windows => modifiers.control && !modifiers.platform,
    }
}
