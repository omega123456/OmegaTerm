use std::path::{Path, PathBuf};

use gpui::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div,
};
use gpui_component::WindowExt as _;

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::state::Application;
use crate::application::worktrees::list::{RowText, WorktreeRow};

use super::controls::{SMALL_TEXT_SIZE, text_button};
use super::framed_dialog::{DIALOG_BUTTON_HEIGHT, FramedDialog, show_framed_dialog};
use super::whole_name::name_told_whole_when_cut;

const NOTHING: &str = "There are no worktrees to clean up.";
const GAP: f32 = 12.0;
const ROW_PADDING: f32 = 6.0;
const HIGHEST_LIST: f32 = 344.0;

pub struct WorktreeListDialog {
    application: Entity<Application>,
    _changes: Subscription,
}

struct ShownRow {
    name: String,
    folder: PathBuf,
    text: RowText,
}

impl WorktreeListDialog {
    pub fn show(application: &Entity<Application>, window: &mut Window, cx: &mut App) {
        let view = cx.new(|cx| Self {
            application: application.clone(),
            _changes: cx.observe(application, |_, _, cx| cx.notify()),
        });
        show_framed_dialog(&view, window, cx);
    }

    fn colours<'app>(&self, cx: &'app App) -> &'app WindowColours {
        self.application.read(cx).appearance().colours()
    }

    fn use_row(&self, folder: &Path, cx: &mut Context<Self>) {
        self.application.update(cx, |application, cx| {
            application.use_row_of_worktree(folder, cx);
        });
    }

    fn rows(&self, cx: &App) -> Vec<ShownRow> {
        let application = self.application.read(cx);
        let Some(list) = application.worktree_list() else {
            return Vec::new();
        };
        let shown = |row: &WorktreeRow| {
            let folder = row.worktree.folder.clone();
            let open_panes = application.panes_in_working_copy(&folder);
            ShownRow {
                name: row.worktree.shown_name(),
                text: row.text(&open_panes),
                folder,
            }
        };
        list.rows.iter().map(shown).collect()
    }

    fn close(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.close_dialog(cx);
        self.application
            .update(cx, Application::close_worktree_list);
    }

    fn row(&self, row: &ShownRow, cx: &Context<Self>) -> Div {
        let colours = *self.colours(cx);
        let button = self.action_button(row, cx);
        let selector = format!("worktree-{}", row.name);
        div()
            .debug_selector(move || selector)
            .flex()
            .items_center()
            .gap(sized(GAP))
            .py(sized(ROW_PADDING))
            .min_h(sized(DIALOG_BUTTON_HEIGHT + ROW_PADDING + ROW_PADDING))
            .child(names(row, &colours))
            .children(button)
    }

    fn action_button(&self, row: &ShownRow, cx: &Context<Self>) -> Option<AnyElement> {
        let colours = *self.colours(cx);
        let folder = row.folder.clone();
        let label = row.text.action?.label();
        let button = text_button(format!("{label}: {}", row.name), label, &colours)
            .aria_label(format!("{label}, {}", row.name))
            .on_click(cx.listener(move |dialog, _, _, cx| dialog.use_row(&folder, cx)));
        Some(button.into_any_element())
    }
}

fn names(row: &ShownRow, colours: &WindowColours) -> Div {
    div()
        .flex()
        .flex_1()
        .flex_col()
        .min_w_0()
        .child(name_told_whole_when_cut(row.name.clone()).font_weight(FontWeight::MEDIUM))
        .child(
            div()
                .text_size(sized(SMALL_TEXT_SIZE))
                .text_color(colours.quiet)
                .child(row.text.note.clone()),
        )
}

impl FramedDialog for WorktreeListDialog {
    fn title(&self, cx: &App) -> SharedString {
        let list = self.application.read(cx).worktree_list();
        let project = list.map(|list| list.place.project.as_str());
        format!("Worktrees of {}", project.unwrap_or_default()).into()
    }

    fn application(&self) -> &Entity<Application> {
        &self.application
    }

    fn when_cancelled(application: &Entity<Application>, cx: &mut App) {
        application.update(cx, Application::close_worktree_list);
    }

    fn footer(view: &Entity<Self>, cx: &App) -> Option<AnyElement> {
        let colours = *view.read(cx).colours(cx);
        let view = view.clone();
        let close = text_button("close-worktrees", "Close", &colours)
            .min_h(sized(DIALOG_BUTTON_HEIGHT))
            .on_click(move |_, window, cx| {
                view.update(cx, |dialog, cx| dialog.close(window, cx));
            });
        let footer = div().flex().w_full().justify_end().child(close);
        Some(footer.into_any_element())
    }
}

impl Render for WorktreeListDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colours = *self.colours(cx);
        let rows = self.rows(cx);
        let nothing = rows
            .is_empty()
            .then(|| div().text_color(colours.quiet).child(NOTHING));
        div()
            .id("worktree-list")
            .max_h(sized(HIGHEST_LIST))
            .overflow_y_scroll()
            .children(nothing)
            .children(rows.iter().map(|row| self.row(row, cx)))
    }
}
