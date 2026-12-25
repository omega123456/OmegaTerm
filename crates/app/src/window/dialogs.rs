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
use omegaterm_engine::elapsed::elapsed_text;

use crate::app_zoom::{drawn_length, sized};
use crate::appearance::WindowColours;
use crate::application::questions::{Answer, Question, StoppedProgram};
use crate::application::state::Application;

use super::controls::{CheckboxName, SMALL_TEXT_SIZE, checkbox, dangerous_button, text_button};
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
const MARK_FRAME: f32 = 20.0;
const MARK_SIZE: f32 = 14.0;
const CORNER: f32 = 6.0;
const SKIP_LABEL: &str = "Don't ask again for commands. Agents always ask.";

pub fn show_question(application: &Entity<Application>, window: &mut Window, cx: &mut App) {
    let Some(question) = application.read(cx).question().cloned() else {
        return;
    };
    let view = QuestionView {
        application: application.clone(),
        question: Rc::new(question),
        asks_again: Rc::new(Cell::new(true)),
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
    asks_again: Rc<Cell<bool>>,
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
        let note = question
            .note
            .map(|note| div().text_color(colours.quiet).child(note));
        let preview = question
            .preview
            .clone()
            .map(|preview| self.preview(preview, colours));
        let stopped = question
            .stopped
            .iter()
            .map(|program| stopped_row(program, colours));
        let skip = question.can_be_switched_off.then(|| self.skip_choice());
        div()
            .flex()
            .flex_col()
            .gap(sized(GAP))
            .children(note)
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
            .children(skip)
            .into_any_element()
    }

    fn preview(&self, preview: String, colours: &WindowColours) -> AnyElement {
        div()
            .truncate()
            .px(sized(GAP))
            .py(sized(BUTTON_GAP))
            .rounded(sized(CORNER))
            .border_1()
            .border_color(colours.line)
            .bg(colours.terminal)
            .child(preview)
            .into_any_element()
    }

    fn skip_choice(&self) -> AnyElement {
        let asks_again = Rc::clone(&self.asks_again);
        let is_skipped = !asks_again.get();
        let name = CheckboxName {
            id: "skip-asking",
            label: SKIP_LABEL,
        };
        checkbox(name, is_skipped, &self.colours)
            .on_click(move |is_skipped, window, _| {
                asks_again.set(!is_skipped);
                window.refresh();
            })
            .into_any_element()
    }

    fn buttons(&self) -> AnyElement {
        let colours = &self.colours;
        let answers = self.question.answers;
        let plain = |label, answer| self.answering(answer, text_button(label, label, colours));
        let other = answers.other.map(|label| plain(label, Answer::Other));
        let asks_again = self.asks_again.get();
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
            .child(self.answering(Answer::Confirm { asks_again }, confirm))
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
