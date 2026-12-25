use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div,
};
use gpui_component::WindowExt as _;
use gpui_component::input::{InputEvent, InputState};
use omegaterm_engine::contract::worktrees::WorktreeProblem;
use omegaterm_engine::workspace::split_tree::Edge;

use crate::app_zoom::sized;
use crate::application::state::Application;
use crate::application::worktrees::making::{MakingStage, WorktreeSpot};
use crate::application::worktrees::name_answer::NameStep;
use crate::application::worktrees::texts::problem_text;

use super::controls::{main_button, switched_off_button, text_button};
use super::field_dialog::{FieldDialog, FieldDialogBody, show_field_dialog};
use super::framed_dialog::{DIALOG_BUTTON_HEIGHT, FramedDialog};
use super::in_window::InWindow;
use super::name_field::NameField;

const MAIN_BUTTON: &str = "make-worktree";
const CREATING: &str = "Creating the worktree.";
const STILL_CREATING: &str = "Still creating. Large repositories can take a while.";

pub struct WorktreeDialog {
    application: Entity<Application>,
    field: Entity<InputState>,
    has_failed: bool,
    _subscriptions: [Subscription; 2],
}

struct Situation {
    note: String,
    is_problem: bool,
    main_button: MainButton,
}

struct MainButton {
    label: &'static str,
    can_be_used: bool,
}

impl WorktreeDialog {
    pub fn show(application: &Entity<Application>, window: &mut Window, cx: &mut App) {
        let Some(to_make) = application.read(cx).worktree_to_make() else {
            return;
        };
        let suggested_name = to_make.overview.suggested_name.clone();
        let field = cx.new(|cx| InputState::new(window, cx).default_value(suggested_name));
        let view = cx.new(|cx| Self {
            application: application.clone(),
            _subscriptions: [
                cx.observe_in(application, window, |dialog: &mut Self, _, window, cx| {
                    dialog.follow_creation(InWindow { window, cx });
                }),
                cx.subscribe_in(&field, window, |dialog: &mut Self, _, event, _, cx| {
                    dialog.take_input_event(event, cx);
                }),
            ],
            field,
            has_failed: false,
        });
        show_field_dialog(&view, window, cx);
    }

    fn take_input_event(&self, event: &InputEvent, cx: &mut Context<Self>) {
        match event {
            InputEvent::PressEnter { .. } => self.go_on(cx),
            InputEvent::Change => self
                .application
                .update(cx, Application::forget_worktree_problem),
            InputEvent::Focus | InputEvent::Blur => {}
        }
    }

    fn follow_creation(&mut self, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        let to_make = self.application.read(cx).worktree_to_make();
        let has_failed =
            to_make.is_some_and(|to_make| matches!(to_make.stage, MakingStage::Failed(_)));
        let has_just_failed = has_failed && !self.has_failed;
        self.has_failed = has_failed;
        if has_just_failed {
            self.field.update(cx, |field, cx| field.focus(window, cx));
        }
        cx.notify();
    }

    fn typed_name(&self, cx: &App) -> String {
        self.field.read(cx).value().to_string()
    }

    fn go_on(&self, cx: &mut Context<Self>) {
        let name = self.typed_name(cx);
        self.application.update(cx, |application, cx| {
            application.choose_worktree_name(&name, cx);
        });
    }

    fn cancel(&self, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        window.close_dialog(cx);
        self.application
            .update(cx, Application::stop_making_worktree);
    }

    fn situation(&self, cx: &App) -> Option<Situation> {
        let application = self.application.read(cx);
        let to_make = application.worktree_to_make()?;
        match &to_make.stage {
            MakingStage::Choosing => self.situation_while_choosing(to_make.source.spot, cx),
            MakingStage::Creating(creation) => {
                let note = match creation.is_taking_long {
                    true => STILL_CREATING,
                    false => CREATING,
                };
                Some(Situation {
                    note: note.into(),
                    is_problem: false,
                    main_button: MainButton {
                        label: "Creating\u{2026}",
                        can_be_used: false,
                    },
                })
            }
            MakingStage::Failed(problem) => Some(situation_after(*problem)),
        }
    }

    fn situation_while_choosing(&self, spot: WorktreeSpot, cx: &App) -> Option<Situation> {
        let name = self.typed_name(cx);
        let answer = self.application.read(cx).answer_to_worktree_name(&name)?;
        let is_problem = answer.step == NameStep::Refused;
        let label = match answer.step {
            NameStep::Show(_) => "Show it",
            NameStep::Refused | NameStep::Make | NameStep::Open(_) => name_of(spot),
        };
        Some(Situation {
            note: answer.note,
            is_problem,
            main_button: MainButton {
                label,
                can_be_used: !is_problem,
            },
        })
    }

    fn is_creating(&self, cx: &App) -> bool {
        let to_make = self.application.read(cx).worktree_to_make();
        to_make.is_some_and(|to_make| matches!(to_make.stage, MakingStage::Creating(_)))
    }

    fn name_field(&self, cx: &App) -> NameField<'_> {
        NameField {
            field: &self.field,
            selector: "worktree-branch",
            label: "Branch",
            is_switched_off: self.is_creating(cx),
        }
    }

    fn go_on_button(&self, button: &MainButton, cx: &Context<Self>) -> AnyElement {
        let colours = *self.application.read(cx).appearance().colours();
        if !button.can_be_used {
            return switched_off_button(MAIN_BUTTON, button.label, &colours)
                .min_h(sized(DIALOG_BUTTON_HEIGHT))
                .into_any_element();
        }
        main_button(MAIN_BUTTON, button.label, &colours)
            .min_h(sized(DIALOG_BUTTON_HEIGHT))
            .on_click(cx.listener(|dialog, _, _, cx| dialog.go_on(cx)))
            .into_any_element()
    }
}

const fn name_of(spot: WorktreeSpot) -> &'static str {
    match spot {
        WorktreeSpot::Tab => "Open tab",
        WorktreeSpot::Beside(Edge::Bottom | Edge::Top) => "Split down",
        WorktreeSpot::Beside(Edge::Right | Edge::Left) => "Split right",
    }
}

fn situation_after(problem: WorktreeProblem) -> Situation {
    Situation {
        note: problem_text(problem).into(),
        is_problem: true,
        main_button: MainButton {
            label: "Try again",
            can_be_used: true,
        },
    }
}

impl FieldDialog for WorktreeDialog {
    fn field(&self) -> &Entity<InputState> {
        &self.field
    }
}

impl FramedDialog for WorktreeDialog {
    fn title(&self, cx: &App) -> SharedString {
        let to_make = self.application.read(cx).worktree_to_make();
        let project = to_make.map(|to_make| to_make.overview.place.project.as_str());
        format!("New worktree for {}", project.unwrap_or_default()).into()
    }

    fn application(&self) -> &Entity<Application> {
        &self.application
    }

    fn when_cancelled(application: &Entity<Application>, cx: &mut App) {
        application.update(cx, Application::stop_making_worktree);
    }
}

impl Render for WorktreeDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colours = *self.application.read(cx).appearance().colours();
        let Some(situation) = self.situation(cx) else {
            return div();
        };
        let note_colour = match situation.is_problem {
            true => colours.statuses.failed,
            false => colours.quiet,
        };
        let note = div()
            .id("worktree-note")
            .role(Role::Status)
            .aria_label(situation.note.clone())
            .text_color(note_colour)
            .child(situation.note);
        let cancel = text_button("Cancel", "Cancel", &colours)
            .min_h(sized(DIALOG_BUTTON_HEIGHT))
            .on_click(cx.listener(|dialog, _, window, cx| {
                dialog.cancel(InWindow { window, cx });
            }));
        FieldDialogBody {
            label: "Branch",
            field: self.name_field(cx).drawn(&colours),
            note: Some(div().child(note)),
            buttons: vec![
                cancel.into_any_element(),
                self.go_on_button(&situation.main_button, cx),
            ],
        }
        .drawn()
    }
}
