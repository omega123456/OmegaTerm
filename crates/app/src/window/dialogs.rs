use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, Div, Entity, FontWeight, InteractiveElement as _, IntoElement as _,
    ParentElement as _, Stateful, StatefulInteractiveElement as _, Styled, Window, div,
    prelude::FluentBuilder as _,
};
use gpui_component::WindowExt as _;
use gpui_component::dialog::AlertDialog;
use omegaterm_engine::contract::worktrees::ChangedFile;
use omegaterm_engine::elapsed::elapsed_text;

use crate::app_zoom::{drawn_length, sized};
use crate::appearance::WindowColours;
use crate::application::questions::{
    Answer, Question, QuestionChoice, QuestionKind, StoppedProgram,
};
use crate::application::state::Application;
use crate::application::worktrees::clean_up_question::{CleanProject, CleanWorktrees};

use super::controls::{
    CheckboxName, ROOM_AROUND_CHECKBOX, SMALL_TEXT_SIZE, checkbox, dangerous_button, text_button,
};
use super::floating::floating_shadow;
use super::marks::{Mark, agent_mark};

pub const DIALOG_WIDTH: f32 = 420.0;
const PADDING: f32 = 20.0;
const TEXT_SIZE: f32 = 13.0;
const GAP: f32 = 12.0;
const ROW_GAP: f32 = 10.0;
const ROW_PADDING: f32 = 6.0;
const BUTTON_GAP: f32 = 8.0;
const BUTTON_HEIGHT: f32 = 32.0;
const HIGHEST_LIST: f32 = 224.0;
const HIGHEST_LIST_OF_FILES: f32 = 112.0;
const NEW_FILE_NOTE: &str = " (new)";
const MARK_FRAME: f32 = 20.0;
const MARK_SIZE: f32 = 14.0;
const CORNER: f32 = 6.0;

pub fn show_question(application: &Entity<Application>, window: &mut Window, cx: &mut App) {
    let Some(question) = application.read(cx).question().cloned() else {
        return;
    };
    let view = QuestionView {
        application: application.clone(),
        question: Rc::new(question),
        is_choice_ticked: Rc::new(Cell::new(false)),
        colours: *application.read(cx).appearance().colours(),
    };
    window.open_alert_dialog(cx, move |dialog, window, cx| {
        view.with_current_colours(cx).dialog(dialog, window)
    });
}

#[derive(Clone)]
struct QuestionView {
    application: Entity<Application>,
    question: Rc<Question>,
    is_choice_ticked: Rc<Cell<bool>>,
    colours: WindowColours,
}

impl QuestionView {
    fn with_current_colours(&self, cx: &App) -> Self {
        Self {
            colours: *self.application.read(cx).appearance().colours(),
            ..self.clone()
        }
    }

    fn dialog(&self, dialog: AlertDialog, window: &Window) -> AlertDialog {
        let width = drawn_length(DIALOG_WIDTH, window).min(window.viewport_size().width);
        let colours = self.colours;
        let canceller = self.clone();
        looks_like_a_question(dialog, &colours)
            .title(self.question.title.clone())
            .width(width)
            .close_button(false)
            .centered()
            .on_ok(|_, _, _| false)
            .on_cancel(move |_, _, cx| {
                canceller.give(Answer::Cancel, cx);
                true
            })
            .footer(self.buttons())
            .child(self.body())
    }

    fn give(&self, answer: Answer, cx: &mut App) {
        self.application
            .update(cx, |application, cx| application.answer(answer, cx));
    }

    fn body(&self) -> AnyElement {
        let colours = &self.colours;
        let question = &self.question;
        let details = self.details();
        let notes = question
            .notes
            .iter()
            .map(|note| div().text_color(colours.quiet).child(note.clone()));
        let preview = question
            .preview
            .clone()
            .map(|preview| self.preview(preview, colours));
        let stopped = question
            .stopped
            .iter()
            .map(|program| stopped_row(program, colours));
        let choice = question.choice.as_ref().map(|choice| self.choice(choice));
        div()
            .flex()
            .flex_col()
            .gap(sized(GAP))
            .children(details)
            .children(notes)
            .children(preview)
            .when(question.stops_programs(), |body| {
                body.child(
                    div()
                        .id("stopped-programs")
                        .max_h(sized(HIGHEST_LIST))
                        .overflow_y_scroll()
                        .children(stopped),
                )
            })
            .children(choice)
            .into_any_element()
    }

    fn preview(&self, preview: String, colours: &WindowColours) -> AnyElement {
        framed_text(colours)
            .truncate()
            .child(preview)
            .into_any_element()
    }

    fn details(&self) -> Option<AnyElement> {
        match &self.question.kind {
            QuestionKind::RemoveCleanWorktrees(selection) => {
                Some(worktree_names(selection, &self.colours))
            }
            _ => self.changed_files(),
        }
    }

    fn changed_files(&self) -> Option<AnyElement> {
        let files = &self.question.changed_files;
        if files.is_empty() {
            return None;
        }
        let lines = files.iter().map(|file| {
            let selector = format!("changed: {}", file.path);
            div()
                .debug_selector(move || selector)
                .child(text_of_changed_file(file))
        });
        Some(scrolling_lines("changed-files", lines, &self.colours))
    }

    fn choice(&self, choice: &QuestionChoice) -> AnyElement {
        let is_ticked = Rc::clone(&self.is_choice_ticked);
        let name = CheckboxName {
            id: "question-choice",
            label: choice.label(),
        };
        let checkbox = checkbox(name, is_ticked.get(), &self.colours).on_click(
            move |is_now_ticked, window, _| {
                is_ticked.set(*is_now_ticked);
                window.refresh();
            },
        );
        div()
            .flex()
            .pb(sized(ROOM_AROUND_CHECKBOX))
            .child(checkbox)
            .into_any_element()
    }

    fn buttons(&self) -> AnyElement {
        let colours = &self.colours;
        let answers = self.question.answers;
        let plain = |label, answer| self.answering(answer, text_button(label, label, colours));
        let other = answers.other.map(|label| plain(label, Answer::Other));
        let is_choice_ticked = self.is_choice_ticked.get();
        let confirm = match self.question.is_dangerous() {
            true => dangerous_button(answers.confirm, answers.confirm, colours),
            false => text_button(answers.confirm, answers.confirm, colours),
        };
        div()
            .flex()
            .w_full()
            .justify_end()
            .gap(sized(BUTTON_GAP))
            .child(plain(answers.cancel, Answer::Cancel))
            .children(other)
            .child(self.answering(Answer::Confirm { is_choice_ticked }, confirm))
            .into_any_element()
    }

    fn answering(&self, answer: Answer, button: Stateful<Div>) -> Stateful<Div> {
        let view = self.clone();
        button
            .min_h(sized(BUTTON_HEIGHT))
            .px(sized(GAP))
            .on_click(move |_, window, cx| {
                window.close_dialog(cx);
                view.give(answer, cx);
            })
    }
}

pub fn looks_like_a_question<AnyDialog: Styled>(
    dialog: AnyDialog,
    colours: &WindowColours,
) -> AnyDialog {
    dialog
        .bg(colours.raised)
        .border_color(colours.floating.edge)
        .shadow(floating_shadow(colours))
        .text_size(sized(TEXT_SIZE))
        .p(sized(PADDING))
}

fn worktree_names(selection: &CleanWorktrees, colours: &WindowColours) -> AnyElement {
    let lines = selection.projects.iter().map(worktrees_in_project);
    scrolling_lines("clean-worktree-names", lines, colours)
}

fn worktrees_in_project(project: &CleanProject) -> Div {
    let names = project
        .worktrees
        .iter()
        .map(|worktree| div().pl(sized(GAP)).child(worktree.shown_name()));
    div()
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(project.name.clone()),
        )
        .children(names)
}

fn scrolling_lines(
    id: &'static str,
    lines: impl IntoIterator<Item = Div>,
    colours: &WindowColours,
) -> AnyElement {
    framed_text(colours)
        .id(id)
        .max_h(sized(HIGHEST_LIST_OF_FILES))
        .overflow_y_scroll()
        .children(lines)
        .into_any_element()
}

fn framed_text(colours: &WindowColours) -> Div {
    div()
        .px(sized(GAP))
        .py(sized(BUTTON_GAP))
        .rounded(sized(CORNER))
        .border_1()
        .border_color(colours.line)
        .bg(colours.terminal)
}

fn text_of_changed_file(file: &ChangedFile) -> String {
    if file.is_new {
        return format!("{}{NEW_FILE_NOTE}", file.path);
    }
    file.path.clone()
}

fn stopped_row(program: &StoppedProgram, colours: &WindowColours) -> AnyElement {
    let mark = Mark::plain(program.status)
        .drawn(colours)
        .size(sized(MARK_SIZE));
    let agent = program
        .agent
        .as_ref()
        .map(|agent| agent_mark(agent, MARK_FRAME, colours));
    let elapsed = program
        .since
        .map(|since| elapsed_text(Instant::now().saturating_duration_since(since)))
        .unwrap_or_default();
    let selector = format!("stopped: {}", program.name);
    div()
        .debug_selector(move || selector)
        .flex()
        .items_center()
        .gap(sized(ROW_GAP))
        .py(sized(ROW_PADDING))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .gap(sized(ROW_PADDING))
                .min_w(sized(MARK_FRAME))
                .children(agent)
                .child(mark),
        )
        .child(
            div()
                .flex()
                .flex_1()
                .flex_col()
                .min_w_0()
                .child(
                    div()
                        .truncate()
                        .font_weight(FontWeight::MEDIUM)
                        .child(program.name.clone()),
                )
                .child(quiet_text(program.place.clone(), colours)),
        )
        .child(quiet_text(elapsed, colours))
        .into_any_element()
}

fn quiet_text(text: String, colours: &WindowColours) -> AnyElement {
    div()
        .truncate()
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colours.quiet)
        .child(text)
        .into_any_element()
}
