use gpui::{
    AnyElement, App, Context, Div, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Role, StatefulInteractiveElement as _, Styled as _, Subscription,
    Window, div,
};
use omegaterm_engine::contract::problems::SettingsProblem;
use omegaterm_engine::contract::settings::{
    NewAgents, SettingChange, SettingName, SettingsRequest, UpdateChecks,
};
use omegaterm_engine::contract::shells::{ShellDescription, ShellId};

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::state::Application;
use crate::window::controls::SMALL_TEXT_SIZE;
use crate::window::controls::{CheckboxName, checkbox};
use crate::window::in_window::InWindow;
use crate::window::strip_notice::update_text;
use crate::window::update_stage::{UpdateRequest, UpdateStage};

use super::agent_hooks::agent_hooks;
use super::controls::{heading, hint, wide_button};
use super::resetting::{Resetting, SettingTitle};
use super::saved_lines_field::{SavedLines, saved_lines_in_use, saved_lines_row};
use super::select_row::{SelectContent, SelectItem, SelectRow};
use super::setting_texts::{new_agents_text, update_checks_text};
use super::typed_field::TypedField;
use super::worktree_folder_field::{
    WorktreeFolderText, worktree_folder_in_use, worktree_folder_row,
};

const SHELL_LABEL: &str = "Opens in new tabs and splits";
const SHELL_HINT: &str = "For another shell in one tab, use the arrow next to the plus.";
const SSH_HINT: &str = "When it's off, typing goes straight to the server's shell.";
const SUDO_HINT: &str = "When it's off, a shell opened by sudo or su is a plain terminal.";
const INPUT_FILE_HINT: &str = "Your own key bindings and abbreviations for the command line. Functions and aliases stay in your shell's files.";
const AGENTS_HINT: &str =
    "Each agent starts again with its own conversation. Agents on servers and in WSL don't.";
const CLOSING_HINT: &str = "Stopping an agent always asks.";
const NEW_AGENTS_LABEL: &str = "When an agent starts others in the background";
const NEW_AGENTS_HINT: &str =
    "At most 4 agents open by themselves at a time. The others wait under the bell.";
const UPDATE_CHECKS_LABEL: &str = "Check for updates";
const PROBLEM_GAP: f32 = 8.0;

pub(super) struct GeneralPage {
    application: Entity<Application>,
    shell: SelectRow<ShellId>,
    new_agents: SelectRow<NewAgents>,
    update_checks: SelectRow<UpdateChecks>,
    saved_lines: Entity<TypedField<SavedLines>>,
    worktree_folder: Entity<TypedField<WorktreeFolderText>>,
    _application_changed: Subscription,
}

impl GeneralPage {
    pub fn new(
        application: &Entity<Application>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let shells = shells_to_choose(application.read(cx));
        let update_checks = update_checks_to_choose(application.read(cx));
        let place = &mut InWindow { window, cx };
        let shell = SelectRow::new(shells, place, |page, shell, cx| {
            page.change(SettingChange::DefaultShell(shell), cx);
        });
        let update_checks = SelectRow::new(update_checks, place, |page, checks, cx| {
            page.change(SettingChange::UpdateChecks(checks), cx)
        });
        let new_agents = new_agents_to_choose(application.read(place.cx));
        let new_agents = SelectRow::new(new_agents, place, |page, choice, cx| {
            page.change(SettingChange::NewAgents(choice), cx);
        });
        let lines_in_use = saved_lines_in_use(application.read(place.cx));
        let saved_lines = TypedField::new(lines_in_use, application, place);
        let folder_in_use = worktree_folder_in_use(application.read(place.cx));
        let worktree_folder = TypedField::new(folder_in_use, application, place);
        Self {
            application: application.clone(),
            shell,
            new_agents,
            update_checks,
            saved_lines,
            worktree_folder,
            _application_changed: cx.observe_in(application, window, |page, _, window, cx| {
                page.follow_application(InWindow { window, cx });
            }),
        }
    }

    fn follow_application(&mut self, mut place: InWindow<'_, '_, Self>) {
        let application = self.application.read(place.cx);
        let shells = shells_to_choose(application);
        let update_checks = update_checks_to_choose(application);
        let new_agents = new_agents_to_choose(application);
        let lines_in_use = saved_lines_in_use(application);
        let folder_in_use = worktree_folder_in_use(application);
        self.shell.show(shells, &mut place);
        self.new_agents.show(new_agents, &mut place);
        self.update_checks.show(update_checks, &mut place);
        TypedField::follow(&self.saved_lines, lines_in_use, &mut place);
        TypedField::follow(&self.worktree_folder, folder_in_use, &mut place);
        place.cx.notify();
    }

    fn change(&self, change: SettingChange, cx: &App) {
        self.application
            .read(cx)
            .change_settings(SettingsRequest::Change(change));
    }

    fn toggle(
        change: fn(bool) -> SettingChange,
        cx: &Context<Self>,
    ) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
        cx.listener(move |page, is_on: &bool, _, cx| page.change(change(*is_on), cx))
    }

    fn command_line(&self, resetting: &Resetting<'_>, cx: &Context<Self>) -> Div {
        let colours = resetting.colours();
        let general = &self.application.read(cx).settings().general;
        let opening = self.application.clone();
        let ssh_command_line = checkbox(
            CheckboxName {
                id: "ssh-command-line",
                label: "Use the command line over SSH",
            },
            general.ssh_command_line,
            colours,
        )
        .on_click(Self::toggle(SettingChange::SshCommandLine, cx));
        let sudo_command_line = checkbox(
            CheckboxName {
                id: "sudo-command-line",
                label: "Use the command line after sudo and su",
            },
            general.sudo_command_line,
            colours,
        )
        .on_click(Self::toggle(SettingChange::SudoCommandLine, cx));
        div()
            .child(heading("Command line"))
            .child(resetting.beside(SettingName::SshCommandLine, ssh_command_line))
            .child(hint(SSH_HINT, colours))
            .child(resetting.beside(SettingName::SudoCommandLine, sudo_command_line))
            .child(hint(SUDO_HINT, colours))
            .child(
                wide_button("open-input-file", "Open input.fish", colours)
                    .on_click(move |_, _, cx| opening.read(cx).open_input_file()),
            )
            .child(hint(INPUT_FILE_HINT, colours))
    }

    fn agents(&self, resetting: &Resetting<'_>, cx: &Context<Self>) -> Div {
        let colours = resetting.colours();
        let resume_agents = checkbox(
            CheckboxName {
                id: "resume-agents",
                label: "Resume agents after a restart",
            },
            self.application.read(cx).settings().general.resume_agents,
            colours,
        )
        .on_click(Self::toggle(SettingChange::ResumeAgents, cx));
        div()
            .child(heading("Agents"))
            .child(resetting.beside(SettingName::ResumeAgents, resume_agents))
            .child(hint(AGENTS_HINT, colours))
            .child(resetting.title(SettingTitle::label(
                SettingName::NewAgents,
                NEW_AGENTS_LABEL,
            )))
            .child(self.new_agents.drawn())
            .child(hint(NEW_AGENTS_HINT, colours))
            .child(agent_hooks(&self.application, cx))
    }

    fn updates(&self, colours: &WindowColours, cx: &App) -> AnyElement {
        let running = self.application.read(cx);
        let version = running.version();
        let stage = &running.strip().update;
        let state = update_text(stage);
        let status = format!("omegaTerm {version}. {state}");
        let UpdateButton { label, request } = update_button(stage);
        let application = self.application.clone();
        div()
            .child(
                hint(status.clone(), colours)
                    .id("update-status")
                    .role(Role::Status)
                    .aria_label(status),
            )
            .child(
                wide_button("update-button", label, colours).on_click(move |_, _, cx| {
                    application
                        .update(cx, |application, cx| application.answer_update(request, cx));
                }),
            )
            .into_any_element()
    }

    fn settings_file(&self, colours: &WindowColours, cx: &App) -> AnyElement {
        let application = self.application.read(cx);
        let problems = application.settings_problems();
        let rows = problems.iter().map(|problem| problem_row(problem, colours));
        let opening = self.application.clone();
        let explanation = format!(
            "Every setting as text, in {}. Changes apply when you save.",
            application.shown_settings_file()
        );
        div()
            .child(
                wide_button("open-settings-file", "Open settings.toml", colours)
                    .on_click(move |_, _, cx| opening.read(cx).open_settings_file()),
            )
            .child(
                div()
                    .id("settings-problems")
                    .role(Role::List)
                    .aria_label("Problems in the settings file")
                    .flex()
                    .flex_col()
                    .gap(sized(PROBLEM_GAP))
                    .mb(sized(PROBLEM_GAP))
                    .children(rows),
            )
            .child(hint(explanation, colours))
            .into_any_element()
    }
}

struct UpdateButton {
    label: &'static str,
    request: UpdateRequest,
}

const fn update_button(stage: &UpdateStage) -> UpdateButton {
    match stage {
        UpdateStage::Nothing
        | UpdateStage::Checking
        | UpdateStage::UpToDate
        | UpdateStage::NotReached => UpdateButton {
            label: "Check now",
            request: UpdateRequest::Check,
        },
        UpdateStage::Available { .. } => UpdateButton {
            label: "Download",
            request: UpdateRequest::Download,
        },
        UpdateStage::Downloading { .. } => UpdateButton {
            label: "Cancel",
            request: UpdateRequest::CancelDownload,
        },
        UpdateStage::Ready { .. } | UpdateStage::Postponed { .. } => UpdateButton {
            label: "Restart",
            request: UpdateRequest::Restart,
        },
        UpdateStage::Failed => UpdateButton {
            label: "Try again",
            request: UpdateRequest::Download,
        },
    }
}

fn problem_row(problem: &SettingsProblem, colours: &WindowColours) -> AnyElement {
    let place = problem
        .line
        .map(|line| format!("Line {line}. "))
        .unwrap_or_default();
    let text = format!("{place}{}", problem.message);
    div()
        .id(text.clone())
        .role(Role::ListItem)
        .aria_label(text.clone())
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colours.statuses.needs_you)
        .child(text)
        .into_any_element()
}

fn shells_to_choose(application: &Application) -> SelectContent<ShellId> {
    let chosen = application
        .settings()
        .general
        .default_shell(application.platform())
        .clone();
    let installed = application.shells().installed();
    let is_missing = installed.iter().all(|shell| shell.id != chosen);
    let missing = is_missing.then(|| SelectItem {
        value: chosen.clone(),
        title: chosen.label().into(),
    });
    let items = installed.iter().map(shell_item).chain(missing).collect();
    SelectContent {
        offers_search: false,
        label: SHELL_LABEL,
        items,
        chosen,
    }
}

fn shell_item(shell: &ShellDescription) -> SelectItem<ShellId> {
    SelectItem {
        value: shell.id.clone(),
        title: shell.id.label().into(),
    }
}

fn update_checks_to_choose(application: &Application) -> SelectContent<UpdateChecks> {
    let items = UpdateChecks::ALL.iter().map(|checks| SelectItem {
        value: *checks,
        title: update_checks_text(*checks).into(),
    });
    SelectContent {
        offers_search: false,
        label: UPDATE_CHECKS_LABEL,
        items: items.collect(),
        chosen: application.settings().general.update_checks,
    }
}

fn new_agents_to_choose(application: &Application) -> SelectContent<NewAgents> {
    let items = NewAgents::ALL.iter().map(|choice| SelectItem {
        value: *choice,
        title: new_agents_text(*choice).into(),
    });
    SelectContent {
        offers_search: false,
        label: NEW_AGENTS_LABEL,
        items: items.collect(),
        chosen: application.settings().general.new_agents,
    }
}

impl Render for GeneralPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let application = self.application.read(cx);
        let colours = *application.appearance().colours();
        let ask_before_stopping = checkbox(
            CheckboxName {
                id: "ask-before-stopping",
                label: "Ask before stopping a running command",
            },
            application.settings().general.ask_before_stopping,
            &colours,
        )
        .on_click(Self::toggle(SettingChange::AskBeforeStopping, cx));
        let update_checks_title =
            SettingTitle::label(SettingName::UpdateChecks, UPDATE_CHECKS_LABEL);
        let resetting = Resetting {
            application: &self.application,
            is_usable: true,
            cx,
        };
        div()
            .child(heading("Shell"))
            .child(resetting.title(SettingTitle::label(SettingName::DefaultShell, SHELL_LABEL)))
            .child(self.shell.drawn())
            .child(hint(SHELL_HINT, &colours))
            .child(self.command_line(&resetting, cx))
            .child(heading("Output"))
            .child(saved_lines_row(&self.saved_lines, &resetting))
            .child(heading("Worktrees"))
            .child(worktree_folder_row(&self.worktree_folder, &resetting))
            .child(self.agents(&resetting, cx))
            .child(heading("Closing"))
            .child(resetting.beside(SettingName::AskBeforeStopping, ask_before_stopping))
            .child(hint(CLOSING_HINT, &colours))
            .child(heading("Updates"))
            .child(self.updates(&colours, cx))
            .child(resetting.title(update_checks_title))
            .child(self.update_checks.drawn())
            .child(heading("Settings file"))
            .child(self.settings_file(&colours, cx))
    }
}
