use std::path::{Path, PathBuf};

use gpui::{
    AnyElement, App, AppContext as _, Context, Div, Entity, Focusable as _, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Render, ScrollHandle,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _, px,
};
use gpui_component::WindowExt as _;
use gpui_component::input::{InputEvent, InputState};
use gpui_component::scroll::ScrollableElement as _;

use crate::app_zoom::{drawn_length, sized};
use crate::appearance::WindowColours;
use crate::application::state::Application;
use crate::application::worktrees::list::{ProjectState, ProjectWorktrees, RowText, WorktreeList};
use crate::application::worktrees::texts::problem_text;

use super::controls::{FilterLook, SMALL_TEXT_SIZE, filter_field, text_button};
use super::framed_dialog::{DIALOG_BUTTON_HEIGHT, FramedDialog, show_framed_dialog};
use super::revealing::RevealFocusedControl;
use super::whole_name::name_told_whole_when_cut;

const NOTHING: &str = "There are no worktrees to clean up.";
const SEARCH_LABEL: &str = "Search worktrees";
const GAP: f32 = 12.0;
const ROW_PADDING: f32 = 6.0;
const ROOM_FOR_SCROLLBAR: f32 = 12.0;
const HIGHEST_LIST: f32 = 296.0;
const ROOM_OUTSIDE_LIST: f32 = 180.0;

pub struct WorktreeListDialog {
    application: Entity<Application>,
    filter: Entity<InputState>,
    scroll: ScrollHandle,
    _subscriptions: [Subscription; 2],
}

struct ListedProject<'list> {
    project: &'list ProjectWorktrees,
    list: &'list WorktreeList,
}

struct ShownRow {
    name: String,
    spoken_name: String,
    folder: PathBuf,
    text: RowText,
}

impl WorktreeListDialog {
    pub fn new(
        application: &Entity<Application>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder(SEARCH_LABEL));
        let subscriptions = [
            cx.observe(application, |_, _, cx| cx.notify()),
            cx.subscribe(&filter, |dialog, _, event, cx| {
                dialog.search_changed(event, cx)
            }),
        ];
        Self {
            application: application.clone(),
            filter,
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        }
    }

    pub fn show(view: &Entity<Self>, window: &mut Window, cx: &mut App) {
        show_framed_dialog(view, window, cx);
    }

    fn search_changed(&self, event: &InputEvent, cx: &mut Context<Self>) {
        cx.notify();
        if !matches!(event, InputEvent::Change) {
            return;
        }
        let search = self.filter.read(cx).value();
        self.application.update(cx, |application, cx| {
            application.search_worktrees(&search, cx)
        });
    }

    fn colours<'app>(&self, cx: &'app App) -> &'app WindowColours {
        self.application.read(cx).appearance().colours()
    }

    fn use_row(&self, folder: &Path, cx: &mut Context<Self>) {
        self.application.update(cx, |application, cx| {
            application.use_row_of_worktree(folder, cx);
        });
    }

    fn project(&self, shown: ListedProject<'_>, cx: &Context<Self>) -> AnyElement {
        let ListedProject { project, list } = shown;
        let colours = self.colours(cx);
        let id = project.place.main_folder.to_string_lossy().into_owned();
        let application = self.application.read(cx);
        let has_headings = list.projects.len() > 1;
        let project_name = has_headings.then_some(project.place.project.as_str());
        let rows = project
            .rows()
            .iter()
            .filter(|row| list.shows_row(project, row))
            .map(|row| {
                let folder = row.worktree.folder.clone();
                let open_panes = application.panes_in_working_copy(&folder);
                let name = row.worktree.shown_name();
                let spoken_name = spoken_row_name(&name, project_name);
                let shown = ShownRow {
                    name,
                    spoken_name,
                    text: row.text(&open_panes),
                    folder,
                };
                self.row(&shown, cx)
            });
        div()
            .id(id)
            .when(has_headings, |section| {
                section.child(project_heading(project, colours))
            })
            .children(project_note(project).map(|note| quiet_line(note, colours)))
            .children(rows)
            .into_any_element()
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
            .aria_label(format!("{label}, {}", row.spoken_name))
            .on_click(cx.listener(move |dialog, _, _, cx| dialog.use_row(&folder, cx)));
        Some(button.into_any_element())
    }

    fn rows(&self, height: Pixels, cx: &Context<Self>) -> AnyElement {
        let list = self.application.read(cx).worktree_list();
        let projects = list.into_iter().flat_map(|list| {
            list.projects
                .iter()
                .filter(|project| list.shows_project(project))
                .map(|project| self.project(ListedProject { project, list }, cx))
        });
        let has_no_match = list.is_some_and(|list| list.has_search() && list.shown_count() == 0);
        let scroll = self.scroll.clone();
        div()
            .relative()
            .min_h_0()
            .on_action(move |request: &RevealFocusedControl, window, _| {
                request.scroll(&scroll, window)
            })
            .child(
                div()
                    .id("worktree-list")
                    .debug_selector(|| "worktree-list".into())
                    .max_h(height)
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .pr(sized(ROOM_FOR_SCROLLBAR))
                    .children(projects)
                    .when(has_no_match, |rows| {
                        rows.child(quiet_line("No worktree matches.", self.colours(cx)))
                    }),
            )
            .vertical_scrollbar(&self.scroll)
            .into_any_element()
    }

    fn search_field(&self, window: &Window, cx: &App) -> Div {
        let is_focused = self.filter.read(cx).focus_handle(cx).is_focused(window);
        let look = FilterLook {
            label: SEARCH_LABEL,
            colours: self.colours(cx),
            is_focused,
        };
        filter_field(&self.filter, look).debug_selector(|| "worktree-search".into())
    }
}

fn spoken_row_name(name: &str, project: Option<&str>) -> String {
    match project {
        Some(project) => format!("{name}, {project}"),
        None => name.into(),
    }
}

fn project_note(project: &ProjectWorktrees) -> Option<&'static str> {
    match &project.state {
        ProjectState::Reading => Some("Reading…"),
        ProjectState::NotRead(problem) => Some(problem_text(*problem)),
        ProjectState::Read(rows) if rows.is_empty() => Some(NOTHING),
        ProjectState::Read(_) => None,
    }
}

fn project_heading(project: &ProjectWorktrees, colours: &WindowColours) -> Div {
    div()
        .min_w_0()
        .py(sized(ROW_PADDING))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(project.place.project.clone()),
        )
        .child(
            div()
                .text_color(colours.quiet)
                .child(name_told_whole_when_cut(
                    project.place.main_folder.display().to_string(),
                )),
        )
}

fn names(row: &ShownRow, colours: &WindowColours) -> Div {
    div()
        .flex()
        .flex_1()
        .flex_col()
        .min_w_0()
        .child(name_told_whole_when_cut(row.name.clone()).font_weight(FontWeight::MEDIUM))
        .child(quiet_line(row.text.note.clone(), colours))
}

fn quiet_line(text: impl Into<SharedString>, colours: &WindowColours) -> Div {
    div()
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colours.quiet)
        .child(text.into())
}

impl FramedDialog for WorktreeListDialog {
    fn title(&self, cx: &App) -> SharedString {
        let list = self.application.read(cx).worktree_list();
        match list.map(|list| list.projects.as_slice()) {
            Some([project]) => format!("Worktrees of {}", project.place.project).into(),
            _ => "Worktrees".into(),
        }
    }

    fn application(&self) -> &Entity<Application> {
        &self.application
    }

    fn when_cancelled(application: &Entity<Application>, cx: &mut App) {
        application.update(cx, Application::close_worktree_list);
    }

    fn footer(view: &Entity<Self>, cx: &App) -> Option<AnyElement> {
        let dialog = view.read(cx);
        let colours = *dialog.colours(cx);
        let application = dialog.application.clone();
        let clean = remove_all_button(&application, &colours, cx);
        let view = view.clone();
        let close = text_button("close-worktrees", "Close", &colours)
            .min_h(sized(DIALOG_BUTTON_HEIGHT))
            .on_click(move |_, window, cx| {
                view.update(cx, |dialog, cx| dialog.close(window, cx));
            });
        let footer = div()
            .flex()
            .w_full()
            .justify_end()
            .gap(sized(GAP))
            .children(clean)
            .child(close);
        Some(footer.into_any_element())
    }
}

fn remove_all_button(
    application: &Entity<Application>,
    colours: &WindowColours,
    cx: &App,
) -> Option<AnyElement> {
    let count = application.read(cx).clean_worktree_count();
    if count == 0 {
        return None;
    }
    let application = application.clone();
    let label = format!("Remove all clean ({count})");
    let button = text_button("remove-all-clean", label, colours)
        .min_h(sized(DIALOG_BUTTON_HEIGHT))
        .on_click(move |_, _, cx| {
            application.update(cx, Application::ask_to_remove_clean_worktrees)
        });
    Some(button.into_any_element())
}

impl Render for WorktreeListDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = self
            .application
            .read(cx)
            .worktree_list()
            .filter(|list| !list.is_empty());
        let count = list.map(WorktreeList::count_text);
        let colours = self.colours(cx);
        let available = window.viewport_size().height - drawn_length(ROOM_OUTSIDE_LIST, window);
        let height = available.clamp(px(0.0), drawn_length(HIGHEST_LIST, window));
        div()
            .flex()
            .flex_col()
            .gap(sized(ROW_PADDING))
            .when(list.is_some(), |body| {
                body.child(self.search_field(window, cx))
            })
            .children(count.map(|count| quiet_line(count, colours)))
            .child(self.rows(height, cx))
    }
}
