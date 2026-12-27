use gpui::{
    AnyElement, Div, IntoElement, ParentElement as _, StatefulInteractiveElement as _, Styled as _,
    Window, div, prelude::FluentBuilder as _,
};

use crate::app_zoom::{drawn_length, sized};
use crate::appearance::WindowColours;
use crate::application::counted::counted;
use crate::application::state::Application;
use crate::application::worktrees::list::{ProjectState, WorktreeList};
use crate::window::controls::{SMALL_TEXT_SIZE, main_button, switched_off_button};
use crate::window::framed_dialog::DIALOG_BUTTON_HEIGHT;

use super::{Drawing, SIDE_PADDING, STACKED_TOOLS_WIDTH, WorktreeListDialog, quiet_line};

const REMOVE_ALL: &str = "remove-all-clean";
const FOOTER_PADDING_Y: f32 = 12.0;
const FOOTER_GAP: f32 = 14.0;
const KEY_GROUP_GAP: f32 = 12.0;
const KEY_LABEL_GAP: f32 = 4.0;
const BUTTON_PADDING_X: f32 = 14.0;
const BUTTON_CORNER: f32 = 7.0;
const BUTTON_TEXT_SIZE: f32 = 13.0;
const KEY_HINTS: [(&str, &str); 3] = [("↑ ↓", "Move"), ("Enter", "Use row"), ("Esc", "Close")];

pub(super) fn draw(dialog: &WorktreeListDialog, has_rows: bool, place: Drawing<'_, '_>) -> Div {
    let Drawing { window, cx } = place;
    let application = dialog.application.read(cx);
    let colours = dialog.colours(cx);
    let clean = application.clean_worktree_count();
    let narrow = WorktreeListDialog::narrow(window, STACKED_TOOLS_WIDTH);
    let status = match footer_note(application, clean) {
        Some(note) => Some(quiet_line(note, &colours).flex_1()),
        None => (!narrow).then(|| keyboard_hints(&colours)),
    };
    let shows_button = has_rows || application.clean_up_progress().is_some();
    div()
        .flex()
        .gap(sized(FOOTER_GAP))
        .border_t_1()
        .border_color(colours.line)
        .py(sized(FOOTER_PADDING_Y))
        .px(sized(SIDE_PADDING))
        .when(narrow, |footer| footer.flex_col())
        .when(!narrow, |footer| footer.items_center())
        .children(status)
        .when(shows_button, |footer| {
            footer.child(button(dialog, clean, place))
        })
}

fn keyboard_hints(colours: &WindowColours) -> Div {
    let hints = KEY_HINTS.into_iter().map(|(keys, action)| {
        div()
            .flex()
            .items_baseline()
            .gap(sized(KEY_LABEL_GAP))
            .text_size(sized(SMALL_TEXT_SIZE))
            .child(div().text_color(colours.ink).child(keys))
            .child(div().text_color(colours.quiet).child(action))
    });
    div()
        .flex()
        .flex_1()
        .items_center()
        .gap(sized(KEY_GROUP_GAP))
        .children(hints)
}

fn footer_note(application: &Application, clean: usize) -> Option<String> {
    if application.clean_up_progress().is_some() {
        return Some("Removal continues if you close this dialog.".into());
    }
    let hidden = application.hidden_clean_worktree_count();
    if hidden > 0 {
        return Some(match hidden {
            1 => "1 of them is not shown here.".into(),
            count => format!("{count} of them are not shown here."),
        });
    }
    let list = application.worktree_list()?;
    let pending = list.pending_count();
    if pending > 0 {
        return Some(format!(
            "{pending} still being checked. {}",
            match pending {
                1 => "It stays.",
                _ => "They stay.",
            }
        ));
    }
    list.clean_up_note()
        .map(str::to_owned)
        .or_else(|| nothing_clean(list, clean))
}

fn nothing_clean(list: &WorktreeList, clean: usize) -> Option<String> {
    if clean > 0 {
        return None;
    }
    if list
        .projects
        .iter()
        .any(|project| matches!(project.state, ProjectState::Reading))
    {
        return Some("Reading projects…".into());
    }
    (!list.is_empty()).then(|| "Nothing is clean right now.".into())
}

fn button(dialog: &WorktreeListDialog, count: usize, place: Drawing<'_, '_>) -> AnyElement {
    let Drawing { window, cx } = place;
    let application = dialog.application.read(cx);
    let colours = dialog.colours(cx);
    let narrow = WorktreeListDialog::narrow(window, STACKED_TOOLS_WIDTH);
    if let Some(progress) = application.clean_up_progress() {
        let label = format!("Removing {} of {}…", progress.current, progress.total);
        return disabled_button(label, &colours, window);
    }
    if count == 0 {
        return disabled_button("Remove clean worktrees…", &colours, window);
    }
    let label = format!("Remove {}…", counted(count, "clean worktree"));
    let application = dialog.application.clone();
    main_button(REMOVE_ALL, label, &colours)
        .h(sized(DIALOG_BUTTON_HEIGHT))
        .px(sized(BUTTON_PADDING_X))
        .rounded(sized(BUTTON_CORNER))
        .text_size(sized(BUTTON_TEXT_SIZE))
        .whitespace_nowrap()
        .when(narrow, |button| button.w_full())
        .on_click(move |_, _, cx| {
            application.update(cx, Application::ask_to_remove_clean_worktrees)
        })
        .into_any_element()
}

fn disabled_button(
    label: impl Into<gpui::SharedString>,
    colours: &WindowColours,
    window: &Window,
) -> AnyElement {
    let narrow = WorktreeListDialog::narrow(window, STACKED_TOOLS_WIDTH);
    switched_off_button(REMOVE_ALL, label, colours)
        .h(sized(DIALOG_BUTTON_HEIGHT))
        .px(sized(BUTTON_PADDING_X))
        .rounded(drawn_length(BUTTON_CORNER, window))
        .bg(colours.hover)
        .when(narrow, |button| button.w_full())
        .into_any_element()
}
