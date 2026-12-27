use gpui::{
    AnyElement, App, Div, Entity, InteractiveElement as _, IntoElement as _, ParentElement as _,
    Role, StatefulInteractiveElement as _, Styled as _, div,
};
use omegaterm_engine::contract::agent_hooks::{AgentHook, AgentHookRequest, HookState};

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::state::Application;
use crate::window::controls::{SMALL_TEXT_SIZE, text_button};

use super::controls::hint;

const HOOKS_HINT: &str = "After you restart the agent, its hook reports the conversation to resume. Pi also reports its folder. Claude Code reports only its folder. Tabs and panes use it to show the worktree.";
const NEEDS_NO_HOOK: &str = "Needs no hook";
const STARTS_ANEW: &str = "Can't tell its conversation, so it starts a new one";
const ROW_GAP: f32 = 8.0;
const ROW_HEIGHT: f32 = 32.0;

struct HookButton {
    label: &'static str,
    request: AgentHookRequest,
}

pub(super) fn agent_hooks(application: &Entity<Application>, cx: &App) -> Div {
    let state = application.read(cx);
    let colours = *state.appearance().colours();
    let hooks = state.agent_hooks();
    if hooks.is_empty() {
        return div();
    }
    let rows = hooks.iter().map(|hook| row(hook, application, &colours));
    div().child(hint(HOOKS_HINT, &colours)).child(
        div()
            .id("agent-hooks")
            .role(Role::List)
            .aria_label("Agents on this computer")
            .flex()
            .flex_col()
            .gap(sized(ROW_GAP))
            .children(rows),
    )
}

fn row(hook: &AgentHook, application: &Entity<Application>, colours: &WindowColours) -> AnyElement {
    let action = button_for(hook).map(|button| {
        let place = ButtonPlace {
            application,
            colours,
        };
        drawn_button(button, hook, place)
    });
    let note = note_about(hook).map(|note| {
        div()
            .text_size(sized(SMALL_TEXT_SIZE))
            .text_color(colours.quiet)
            .child(note)
    });
    let problem = hook.problem.clone().map(|problem| {
        div()
            .text_size(sized(SMALL_TEXT_SIZE))
            .text_color(colours.statuses.needs_you)
            .child(problem)
    });
    div()
        .id(format!("agent-hook-{}", hook.agent.0))
        .role(Role::ListItem)
        .aria_label(spoken_row(hook))
        .flex()
        .items_center()
        .gap(sized(ROW_GAP))
        .min_h(sized(ROW_HEIGHT))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(hook.name.clone())
                .children(note)
                .children(problem),
        )
        .children(action)
        .into_any_element()
}

fn drawn_button(button: HookButton, hook: &AgentHook, place: ButtonPlace<'_>) -> AnyElement {
    let HookButton { label, request } = button;
    let application = place.application.clone();
    text_button(
        format!("change-hook-{}", hook.agent.0),
        label,
        place.colours,
    )
    .flex_none()
    .aria_label(format!("{label}: {}", hook.name))
    .on_click(move |_, _, cx| {
        application.read(cx).change_agent_hook(request.clone());
    })
    .into_any_element()
}

struct ButtonPlace<'row> {
    application: &'row Entity<Application>,
    colours: &'row WindowColours,
}

fn button_for(hook: &AgentHook) -> Option<HookButton> {
    match hook.state {
        HookState::NotNeeded | HookState::NotOffered => None,
        HookState::NotAnswered | HookState::Declined => Some(HookButton {
            label: "Add hook",
            request: AgentHookRequest::Add(hook.agent.clone()),
        }),
        HookState::Added => Some(HookButton {
            label: "Remove hook",
            request: AgentHookRequest::Remove(hook.agent.clone()),
        }),
    }
}

fn note_about(hook: &AgentHook) -> Option<String> {
    match hook.state {
        HookState::NotNeeded => Some(NEEDS_NO_HOOK.into()),
        HookState::NotOffered => Some(STARTS_ANEW.into()),
        HookState::NotAnswered | HookState::Declined | HookState::Added => hook
            .asks_for_approval
            .then(|| format!("{} may ask you to approve the hook", hook.name)),
    }
}

fn spoken_row(hook: &AgentHook) -> String {
    [
        Some(hook.name.clone()),
        note_about(hook),
        hook.problem.clone(),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(". ")
}
