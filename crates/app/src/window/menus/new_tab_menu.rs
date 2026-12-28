use gpui::{Div, ParentElement as _, SharedString, Styled as _, div};
use gpui_component::menu::PopupMenuItem;
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::shells::{CommandLineKind, ShellId};
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::app_zoom::{drawn_length, sized};
use crate::application::state::Application;
use crate::icons::{ControlIcon, control_icon};
use crate::window::picture::Picture;
use crate::window::whole_name::NamePlace;

use super::menu_parts::{ActionOfPane, ItemText, MenuParts, clickable_line, line_with, quiet_note};
use super::widest_shell_menu;
use super::worktree_items::{clean_up_item, new_worktree_item};

const ICON_SIZE: f32 = 16.0;
const GAP: f32 = 12.0;
const SPACE_BESIDE_A_NAME: f32 = 252.0;

pub fn items(parts: &MenuParts<'_>) -> Vec<PopupMenuItem> {
    let shells = parts.state.shells().installed();
    let shell_items = shells.iter().map(|shell| shell_item(&shell.id, parts));
    let focused_pane = parts.state.workspace().focused_pane().map(|pane| pane.id);
    let new_group = ActionOfPane {
        action: ShortcutAction::NewGroup,
        pane: focused_pane,
    };
    let new_things = [
        PopupMenuItem::separator(),
        new_worktree_item(focused_pane, parts),
        parts.action_item(new_group, Application::add_group),
        PopupMenuItem::separator(),
        clean_up_item(parts),
        parts.item(
            ItemText::plain("Change the default shell"),
            |application, cx| application.open_settings(SettingsPage::General, cx),
        ),
    ];
    shell_items.chain(new_things).collect()
}

fn shell_item(shell: &ShellId, parts: &MenuParts<'_>) -> PopupMenuItem {
    let colours = parts.colours();
    let is_default = parts.state.shells().usable() == *shell;
    let text = ItemText {
        label: shell.label().into(),
        note: note_about(shell),
    };
    let label = SharedString::from(spoken_name(&text, is_default));
    let spoken = label.clone();
    let application = parts.application.clone();
    let picture = Picture::of_shell(shell);
    let shell = shell.clone();
    PopupMenuItem::element(move |window, _| {
        let place = NamePlace {
            name: text.label.clone(),
            room: widest_shell_menu(window) - drawn_length(SPACE_BESIDE_A_NAME, window),
        };
        let name = place.filled_with(text.label.clone(), window);
        let note = text.note.clone().map(|note| quiet_note(note, &colours));
        let line = div()
            .flex()
            .w_full()
            .min_w_0()
            .items_center()
            .gap(sized(GAP))
            .child(picture.in_pane_slot(&colours))
            .child(line_with(name, note))
            .children(is_default.then(|| default_mark(&colours)));
        clickable_line(&spoken, line, &colours)
    })
    .accessibility_label(label)
    .on_click(move |_, _, cx| {
        application.update(cx, |application, cx| application.open_tab(&shell, cx));
    })
}

fn default_mark(colours: &crate::appearance::WindowColours) -> Div {
    quiet_note("Default".into(), colours)
        .flex()
        .items_center()
        .gap(sized(GAP))
        .child(
            control_icon(ControlIcon::Check)
                .size(sized(ICON_SIZE))
                .text_color(colours.quiet),
        )
}

fn note_about(shell: &ShellId) -> Option<SharedString> {
    let is_a_linux_system = matches!(shell, ShellId::Wsl(_));
    if is_a_linux_system {
        return None;
    }
    match shell.command_line() {
        CommandLineKind::HiddenFish => None,
        CommandLineKind::OwnFish => Some("Your own fish setup".into()),
        CommandLineKind::Plain => Some("No command line".into()),
    }
}

fn spoken_name(text: &ItemText, is_default: bool) -> String {
    let default_mark = is_default.then(|| "Default".into());
    [Some(text.label.clone()), text.note.clone(), default_mark]
        .into_iter()
        .flatten()
        .collect::<Vec<SharedString>>()
        .join(", ")
}
